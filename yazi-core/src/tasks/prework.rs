use hashbrown::HashMap;
use yazi_config::{YAZI, plugin::MAX_FETCHERS};
use yazi_fs::{File, Files, FilesOp, FsHash64, SortBy, mounts::PARTITIONS};
use yazi_shared::{path::PathBufDyn, url::UrlLike};

use super::Tasks;
use crate::mgr::Mimetype;

impl Tasks {
	pub fn fetch_paged(&self, paged: &[File], mimetype: &Mimetype) {
		let mut loaded = self.scheduler.fetch.loaded.lock();
		let mut tasks: [Vec<_>; MAX_FETCHERS as usize] = Default::default();
		for f in paged {
			let hash = f.hash_u64();
			for g in YAZI.plugin.fetchers(f, mimetype.get(&f.url).unwrap_or_default()) {
				match loaded.get_mut(&hash) {
					Some(n) if *n & (1 << g.idx) != 0 => continue,
					Some(n) => *n |= 1 << g.idx,
					None => _ = loaded.put(hash, 1 << g.idx),
				}
				tasks[g.idx as usize].push(f.clone());
			}
		}

		drop(loaded);
		for (i, tasks) in tasks.into_iter().enumerate() {
			if !tasks.is_empty() {
				self.scheduler.fetch_paged(&YAZI.plugin.fetchers[i], tasks);
			}
		}
	}

	pub fn preload_paged(&self, paged: &[File], mimetype: &Mimetype) {
		let mut loaded = self.scheduler.preload.loaded.lock();
		for f in paged {
			let hash = f.hash_u64();
			for p in YAZI.plugin.preloaders(f, mimetype.get(&f.url).unwrap_or_default()) {
				match loaded.get_mut(&hash) {
					Some(n) if *n & (1 << p.idx) != 0 => continue,
					Some(n) => *n |= 1 << p.idx,
					None => _ = loaded.put(hash, 1 << p.idx),
				}
				self.scheduler.preload_paged(p, f);
			}
		}
	}

	pub fn prework_sorted(&self, targets: &Files) {
		if targets.sorter().by != SortBy::Size {
			return;
		}

		let targets: Vec<_> = {
			let loading = self.scheduler.size.sizing.read();
			targets
				.iter()
				.filter(|f| {
					f.is_dir() && !targets.sizes.contains_key(&f.urn()) && !loading.contains(&f.url)
				})
				.map(|f| &f.url)
				.collect()
		};
		if targets.is_empty() {
			return;
		}

		let mut loading = self.scheduler.size.sizing.write();
		for &target in &targets {
			loading.insert(target.clone());
		}

		self.scheduler.prework_size(targets);
	}

	pub fn prework_paged_sizes(&self, paged: &[File], sizes: &HashMap<PathBufDyn, u64>) {
		let partitions = PARTITIONS.read();
		let loading = self.scheduler.size.sizing.read();

		let mut to_schedule: Vec<_> = Vec::new();
		let mut xattr_results: HashMap<PathBufDyn, u64> = HashMap::new();
		let mut parent_url = None;

		for f in paged {
			if !f.is_dir() || sizes.contains_key(&f.urn()) || loading.contains(&f.url) {
				continue;
			}

			if partitions.is_network(f.cha) || partitions.is_pseudo(f.cha, f.url.as_local()) {
				continue;
			}

			#[cfg(target_os = "linux")]
			if partitions.is_ceph(f.cha) {
				if let Some(path) = f.url.as_local() {
					if let Some(size) = yazi_fs::provider::local::SizeCalculator::try_xattr_size(path) {
						parent_url.get_or_insert_with(|| f.url.parent().unwrap().into());
						xattr_results.insert(f.urn().into(), size);
						continue;
					}
				}
			}

			to_schedule.push(&f.url);
		}

		drop(loading);
		drop(partitions);

		// Emit xattr-based sizes directly
		if let Some(parent) = parent_url {
			if !xattr_results.is_empty() {
				FilesOp::Size(parent, xattr_results).emit();
			}
		}

		// Schedule remaining dirs for async calculation
		if !to_schedule.is_empty() {
			let mut loading = self.scheduler.size.sizing.write();
			to_schedule.retain(|u| loading.insert((*u).clone()));

			if !to_schedule.is_empty() {
				self.scheduler.prework_size(to_schedule);
			}
		}
	}
}

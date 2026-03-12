use std::ops::Deref;

use parking_lot::RwLock;
use yazi_shared::RoCell;

use super::Partition;
use crate::cha::Cha;

pub(super) type Locked = RwLock<Partitions>;

pub static PARTITIONS: RoCell<Locked> = RoCell::new();

#[derive(Default)]
pub struct Partitions {
	pub(super) inner:       Vec<Partition>,
	#[cfg(target_os = "linux")]
	pub(super) linux_cache: hashbrown::HashSet<String>,
	#[cfg(target_os = "macos")]
	pub(super) need_update: bool,
}

impl Deref for Partitions {
	type Target = Vec<Partition>;

	fn deref(&self) -> &Self::Target { &self.inner }
}

impl Partitions {
	#[cfg(unix)]
	pub fn by_dev(&self, dev: u64) -> Option<&Partition> {
		self.inner.iter().find(|p| p.rdev == Some(dev))
	}

	#[cfg(unix)]
	pub fn by_path(&self, path: &std::path::Path) -> Option<&Partition> {
		self.inner
			.iter()
			.filter_map(|p| p.dist.as_deref().map(|d| (p, d)))
			.filter(|(_, d)| path.starts_with(d))
			.max_by_key(|(_, d)| d.as_os_str().len())
			.map(|(p, _)| p)
	}

	pub fn timeless(&self, _cha: Cha) -> bool {
		#[cfg(any(target_os = "linux", target_os = "macos"))]
		{
			self.by_dev(_cha.dev).is_some_and(|p| p.timeless())
		}
		#[cfg(not(any(target_os = "linux", target_os = "macos")))]
		{
			// For now, assume other targets update directory mtime correctly
			false
		}
	}

	pub fn soundless(&self, _cha: Cha) -> bool {
		#[cfg(any(target_os = "linux", target_os = "macos"))]
		{
			self.by_dev(_cha.dev).is_some_and(|p| p.soundless())
		}
		#[cfg(not(any(target_os = "linux", target_os = "macos")))]
		{
			// For now, assume other targets emit change notifications correctly
			false
		}
	}

	pub fn is_network(&self, _cha: Cha) -> bool {
		#[cfg(any(target_os = "linux", target_os = "macos"))]
		{
			self.by_dev(_cha.dev).is_some_and(|p| p.is_network())
		}
		#[cfg(not(any(target_os = "linux", target_os = "macos")))]
		{
			false
		}
	}

	pub fn is_pseudo(&self, _cha: Cha, _path: Option<&std::path::Path>) -> bool {
		use std::path::Path;

		if let Some(path) = _path {
			if path.starts_with(Path::new("/proc"))
				|| path.starts_with(Path::new("/sys"))
				|| path.starts_with(Path::new("/dev"))
			{
				return true;
			}
		}
		false
	}

	pub fn is_ceph(&self, _cha: Cha) -> bool {
		#[cfg(any(target_os = "linux", target_os = "macos"))]
		{
			self.by_dev(_cha.dev).is_some_and(|p| p.is_ceph())
		}
		#[cfg(not(any(target_os = "linux", target_os = "macos")))]
		{
			false
		}
	}
}

local M = {}

local pseudo_prefixes = {
	"/proc", "/sys", "/dev",
}

local function is_pseudo(url)
	local path = tostring(url)
	for _, prefix in ipairs(pseudo_prefixes) do
		if path == prefix or path:sub(1, #prefix + 1) == prefix .. "/" then
			return true
		end
	end
	return false
end

function M:entry()
	local dirs = {}
	for _, f in ipairs(cx.active.current.window) do
		if f.cha.is_dir and not f:size() and not is_pseudo(f.url) then
			dirs[#dirs + 1] = f.url
		end
	end

	for _, url in ipairs(dirs) do
		local it, size = fs.calc_size(url), 0
		while it do
			local next = it:recv()
			if next then
				size = size + next
			else
				break
			end
		end

		local op = fs.op("size", { url = url.parent, sizes = { [url.urn] = size } })
		ya.emit("update_files", { op = op })
	end
end

return M

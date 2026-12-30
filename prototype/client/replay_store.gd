extends RefCounted
# Explicit manual save/load only. Binary file is bounded before decoding.
const MAX_BYTES := 11918
const SLOT := "user://zero_frame_last.zfr"

static func save(data: PackedByteArray, path: String = SLOT) -> bool:
	if data.is_empty() or data.size() > MAX_BYTES: return false
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null: return false
	file.store_buffer(data)
	file.flush()
	var ok := file.get_error() == OK
	file.close()
	return ok

static func load_bytes(path: String = SLOT) -> PackedByteArray:
	var file := FileAccess.open(path, FileAccess.READ)
	if file == null: return PackedByteArray()
	var size := file.get_length()
	if size <= 0 or size > MAX_BYTES:
		file.close()
		return PackedByteArray()
	var data := file.get_buffer(size)
	file.close()
	return data if data.size() == size else PackedByteArray()

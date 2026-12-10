-- Exports the sprite definitions of entity prototypes to script-output/foreskin-map/sprites.jsonl,
-- one JSON object { name, type, graphics } per line. The definitions are written as the
-- prototypes have them; the foreskin-map crate interprets them. Mods omit and invent fields, so
-- every access is guarded and one bad prototype never stops the export (or the game).

local FILE = "foreskin-map/sprites.jsonl"

-- Exported whether or not a fallback field is found, so the reader knows they have no sprite.
local LISTED_TYPES = {
	"assembling-machine", "furnace", "rocket-silo", "mining-drill", "transport-belt", "underground-belt",
	"splitter", "loader", "loader-1x1", "inserter", "container", "logistic-container", "pipe",
	"pipe-to-ground", "electric-pole", "lab", "beacon", "boiler", "generator", "solar-panel",
	"accumulator", "storage-tank", "pump", "offshore-pump", "radar", "roboport", "reactor", "wall",
	"gate", "lamp", "simple-entity-with-owner", "cliff", "resource",
}

local function get(value, ...)
	for _, key in ipairs({ ... }) do
		if type(value) ~= "table" then
			return nil
		end
		value = value[key]
	end
	return value
end

local function layers(...)
	local found = {}
	for index = 1, select("#", ...) do
		local layer = select(index, ...)
		if type(layer) == "table" then
			table.insert(found, layer)
		end
	end
	if #found > 0 then
		return { layers = found }
	end
end

local function four_way(vertical, horizontal)
	if vertical or horizontal then
		vertical = vertical or horizontal
		horizontal = horizontal or vertical
		return { north = vertical, south = vertical, east = horizontal, west = horizontal }
	end
end

local function fallback(prototype)
	return prototype.picture
		or prototype.pictures
		or prototype.animation
		or prototype.structure
		or get(prototype, "graphics_set", "animation")
		or prototype.sprite
end

local function graphics_set_animation(prototype)
	return get(prototype, "graphics_set", "animation") or get(prototype, "graphics_set", "idle_animation")
end

-- Where the picture of a type is when it is not in one of the fallback fields.
local MAIN = {
	["assembling-machine"] = graphics_set_animation,
	["furnace"] = graphics_set_animation,
	["mining-drill"] = graphics_set_animation,
	["rocket-silo"] = function(prototype)
		return graphics_set_animation(prototype) or layers(prototype.base_day_sprite)
	end,
	["lab"] = function(prototype)
		return prototype.off_animation or prototype.on_animation
	end,
	["beacon"] = function(prototype)
		local list = get(prototype, "graphics_set", "animation_list")
		if type(list) ~= "table" then
			return nil
		end
		local animations = {}
		for _, entry in ipairs(list) do
			table.insert(animations, get(entry, "animation"))
		end
		return layers(table.unpack(animations))
	end,
	["generator"] = function(prototype)
		return four_way(prototype.vertical_animation, prototype.horizontal_animation)
	end,
	["gate"] = function(prototype)
		return four_way(prototype.vertical_animation, prototype.horizontal_animation)
	end,
	["pump"] = function(prototype)
		return prototype.animations
	end,
	["lamp"] = function(prototype)
		return prototype.picture_off
	end,
	["accumulator"] = function(prototype)
		return get(prototype, "chargable_graphics", "picture")
	end,
	["roboport"] = function(prototype)
		return layers(prototype.base, prototype.base_patch)
	end,
	["wall"] = function(prototype)
		return get(prototype, "pictures", "single")
	end,
}

local function fields(prototype, ...)
	local graphics = {}
	for _, key in ipairs({ ... }) do
		graphics[key] = prototype[key]
	end
	return graphics
end

-- Types the reader puts together from several parts.
local PARTS = {
	["transport-belt"] = function(prototype)
		return fields(prototype, "belt_animation_set")
	end,
	["underground-belt"] = function(prototype)
		return fields(prototype, "structure", "belt_animation_set")
	end,
	["loader"] = function(prototype)
		return fields(prototype, "structure", "belt_animation_set")
	end,
	["loader-1x1"] = function(prototype)
		return fields(prototype, "structure", "belt_animation_set")
	end,
	["splitter"] = function(prototype)
		return fields(prototype, "structure", "structure_patch", "belt_animation_set")
	end,
	["inserter"] = function(prototype)
		return fields(prototype, "platform_picture", "hand_base_picture", "hand_open_picture")
	end,
	["pipe"] = function(prototype)
		return fields(prototype, "pictures")
	end,
	["infinity-pipe"] = function(prototype)
		return fields(prototype, "pictures")
	end,
	["resource"] = function(prototype)
		return fields(prototype, "stages")
	end,
}

local function graphics_of(type_name, prototype)
	local parts = PARTS[type_name]
	if parts then
		return parts(prototype)
	end
	local main = MAIN[type_name]
	return { main = (main and main(prototype)) or fallback(prototype) }
end

local function export_prototype(type_name, name, prototype, listed)
	local graphics = graphics_of(type_name, prototype)
	if not listed and next(graphics) == nil then
		return
	end
	local record = { name = name, type = type_name, graphics = graphics }
	helpers.write_file(FILE, helpers.table_to_json(record) .. "\n", true)
end

local function export()
	local types, listed = {}, {}
	for _, type_name in ipairs(LISTED_TYPES) do
		types[type_name] = true
		listed[type_name] = true
	end
	for type_name in pairs((defines.prototypes or {}).entity or {}) do
		types[type_name] = true
	end
	for type_name in pairs(types) do
		for name, prototype in pairs(data.raw[type_name] or {}) do
			local ok, message = pcall(export_prototype, type_name, name, prototype, listed[type_name])
			if not ok then
				log("foreskinmap: no sprite for " .. tostring(name) .. ": " .. tostring(message))
			end
		end
	end
end

local ok, message = pcall(export)
if not ok then
	log("foreskinmap: sprite export failed: " .. tostring(message))
end

-- Exports the charted world of the loaded save to script-output/foreskin-map/, read by the
-- foreskin-map crate. One JSON object per line; index.json is written last and marks the export
-- as complete.

local FOLDER = "foreskin-map/"

local SKIPPED_TYPES = {
	["tree"] = true,
	["character"] = true,
	["character-corpse"] = true,
	["corpse"] = true,
	["item-entity"] = true,
	-- Exported by their own query, whatever their force.
	["resource"] = true,
	["cliff"] = true,
}

local BELT_TYPES = {
	["transport-belt"] = true,
	["underground-belt"] = true,
	["splitter"] = true,
	["lane-splitter"] = true,
	["loader"] = true,
	["loader-1x1"] = true,
	["linked-belt"] = true,
}

local CRAFTER_TYPES = {
	["assembling-machine"] = true,
	["furnace"] = true,
	["rocket-silo"] = true,
}

local function write(file, value)
	helpers.write_file(FOLDER .. file, helpers.table_to_json(value) .. "\n", true)
end

local function xy(vector)
	return { x = vector.x or vector[1], y = vector.y or vector[2] }
end

local function entity_record(entity)
	local record = { name = entity.name, position = xy(entity.position), direction = entity.direction }
	local kind = entity.type
	if CRAFTER_TYPES[kind] then
		local recipe = entity.get_recipe()
		if recipe then
			record.recipe = recipe.name
		end
	elseif kind == "underground-belt" then
		record.belt_to_ground_type = entity.belt_to_ground_type
	elseif kind == "splitter" then
		record.splitter_input_priority = entity.splitter_input_priority
		record.splitter_output_priority = entity.splitter_output_priority
		local filter = entity.splitter_filter
		if filter then
			-- A filter on quality alone has no name.
			local name = filter.name
			if name and type(name) ~= "string" then
				name = name.name
			end
			record.splitter_filter = name
		end
	elseif kind == "inserter" then
		record.pickup_position = xy(entity.pickup_position)
		record.drop_position = xy(entity.drop_position)
		record.inserter_stack_size_override = entity.inserter_stack_size_override
	elseif kind == "resource" then
		record.amount = entity.amount
	end
	return record
end

-- An area search also finds entities that only reach into the chunk; each belongs to the chunk
-- holding its position.
local function chunk_entities(surface, chunk, used_entities)
	local records = {}
	local function add(found)
		local position = found.position
		if math.floor(position.x / 32) == chunk.x and math.floor(position.y / 32) == chunk.y then
			used_entities[found.name] = true
			table.insert(records, entity_record(found))
		end
	end
	for _, entity in pairs(surface.find_entities_filtered({ area = chunk.area, force = "player" })) do
		if not SKIPPED_TYPES[entity.type] then
			add(entity)
		end
	end
	for _, entity in pairs(surface.find_entities_filtered({ area = chunk.area, type = { "resource", "cliff" } })) do
		add(entity)
	end
	return records
end

-- Run-length encoded 32x32 tiles, row by row, as { palette index (from 0), count }.
local function chunk_tiles(surface, chunk, palette, palette_index)
	local runs = {}
	local last = nil
	for y = chunk.y * 32, chunk.y * 32 + 31 do
		for x = chunk.x * 32, chunk.x * 32 + 31 do
			local name = surface.get_tile(x, y).name
			local index = palette_index[name]
			if not index then
				index = #palette
				table.insert(palette, name)
				palette_index[name] = index
			end
			if index == last then
				runs[#runs][2] = runs[#runs][2] + 1
			else
				table.insert(runs, { index, 1 })
				last = index
			end
		end
	end
	return runs
end

local function space_exploration_zone(surface)
	local interface = remote.interfaces["space-exploration"]
	if not (interface and interface["get_zone_from_surface_index"]) then
		return nil
	end
	local ok, zone = pcall(remote.call, "space-exploration", "get_zone_from_surface_index", { surface_index = surface.index })
	if not ok or not zone then
		return nil
	end
	local info = { name = zone.name, type = zone.type, index = zone.index, parent_index = zone.parent_index }
	if zone.parent_index and interface["get_zone_from_zone_index"] then
		local found, parent = pcall(remote.call, "space-exploration", "get_zone_from_zone_index", { zone_index = zone.parent_index })
		if found and parent then
			info.parent_name = parent.name
		end
	end
	return info
end

local function export_surface(surface, force, used_entities, used_tiles)
	local file = "surface-" .. surface.index .. ".jsonl"
	local palette, palette_index = {}, {}
	local charted = false
	for chunk in surface.get_chunks() do
		if force.is_chunk_charted(surface, { chunk.x, chunk.y }) then
			charted = true
			local record = { x = chunk.x, y = chunk.y, tiles = chunk_tiles(surface, chunk, palette, palette_index) }
			local entities = chunk_entities(surface, chunk, used_entities)
			-- An empty table would be written as an object, not a list.
			if #entities > 0 then
				record.entities = entities
			end
			write(file, record)
		end
	end
	if not charted then
		return nil
	end
	for _, name in pairs(palette) do
		used_tiles[name] = true
	end
	local info = { index = surface.index, name = surface.name, tiles = palette, zone = space_exploration_zone(surface) }
	if surface.platform then
		info.platform_name = surface.platform.name
	end
	return info
end

-- Reads a value that Factorio 2.0 exposes as a method taking a quality and older APIs as a property.
local function method_or_property(prototype, method, property)
	local ok, value = pcall(function()
		return prototype[method]()
	end)
	if ok and type(value) == "number" then
		return value
	end
	ok, value = pcall(function()
		return prototype[property]
	end)
	if ok and type(value) == "number" then
		return value
	end
	return nil
end

local function entity_prototype(prototype)
	local box = prototype.collision_box
	local record = {
		type = prototype.type,
		tile_width = prototype.tile_width,
		tile_height = prototype.tile_height,
		collision_box = { left_top = xy(box.left_top), right_bottom = xy(box.right_bottom) },
		map_color = prototype.map_color or prototype.friendly_map_color,
	}
	if BELT_TYPES[prototype.type] then
		record.belt_speed = prototype.belt_speed
	end
	if prototype.type == "underground-belt" then
		record.max_underground_distance = prototype.max_underground_distance
	end
	if prototype.type == "inserter" then
		record.rotation_speed = prototype.get_inserter_rotation_speed()
		record.extension_speed = prototype.get_inserter_extension_speed()
		record.bulk = prototype.bulk
		record.inserter_pickup_position = xy(prototype.inserter_pickup_position)
		record.inserter_drop_position = xy(prototype.inserter_drop_position)
	end
	if prototype.type == "beacon" then
		record.supply_area_distance = method_or_property(prototype, "get_supply_area_distance", "supply_area_distance")
		local ok, slots = pcall(function()
			return prototype.module_inventory_size
		end)
		if ok then
			record.module_slots = slots
		end
		ok, slots = pcall(function()
			return prototype.distribution_effectivity
		end)
		if ok then
			record.distribution_effectivity = slots
		end
	end
	if prototype.type == "electric-pole" then
		record.supply_area_distance = method_or_property(prototype, "get_supply_area_distance", "supply_area_distance")
		record.max_wire_distance = method_or_property(prototype, "get_max_wire_distance", "max_wire_distance")
	end
	if prototype.electric_energy_source_prototype ~= nil then
		record.electric = true
	end
	return record
end

local function export()
	local used_entities, used_tiles = {}, {}
	local surfaces = {}
	local force = game.forces["player"]
	if force then
		for _, surface in pairs(game.surfaces) do
			local info = export_surface(surface, force, used_entities, used_tiles)
			if info then
				table.insert(surfaces, info)
			end
		end
	end

	local entities = {}
	for name, prototype in pairs(prototypes.entity) do
		local items = prototype.items_to_place_this
		if used_entities[name] or (items and #items > 0) then
			entities[name] = entity_prototype(prototype)
		end
	end
	local tiles = {}
	for name, _ in pairs(used_tiles) do
		tiles[name] = { map_color = prototypes.tile[name].map_color }
	end

	local index = { mods = script.active_mods, entities = entities, tiles = tiles }
	if #surfaces > 0 then
		index.surfaces = surfaces
	end
	write("index.json", index)
end

script.on_nth_tick(1, function()
	export()
	ENDEXPORTANDJUSTDIE() -- No such function: the error ends the run after one export.
end)

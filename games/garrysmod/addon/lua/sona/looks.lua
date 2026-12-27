-- Works out what an avatar shows. A look is a toggle or a reaction, and later looks win.
--
-- Which looks are active travels as text with one digit per look: all toggles, then all reactions. Example: "101000".

-- Puts toggles and reactions in one list. Parts and materials count from zero in the description, as in the converter.
function Sona.Prepare( build )
	build.looks, build.shapes = {}, {}
	-- An older build is worn until the new one is ready.
	for _, toggle in ipairs( build.toggles ) do toggle.group = toggle.group or "" end
	for _, source in ipairs( { build.toggles, build.reactions } ) do
		for _, entry in ipairs( source ) do
			table.insert( build.looks, entry.look )
			for name in pairs( entry.look.shapes ) do build.shapes[ name ] = true end
		end
	end
end

-- Returns the hidden parts, the materials drawn instead of others, and the shapes with their weights.
function Sona.Combine( build, active )
	local hidden, materials, shapes = {}, {}, {}
	for _, part in ipairs( build.hidden ) do hidden[ part ] = true end
	for i, look in ipairs( build.looks ) do
		if string.sub( active, i, i ) == "1" then
			for _, part in ipairs( look.show ) do hidden[ part ] = nil end
			for _, part in ipairs( look.hide ) do hidden[ part ] = true end
			for _, swap in ipairs( look.materials ) do materials[ swap[ 1 ] ] = swap[ 2 ] end
			for name, weight in pairs( look.shapes ) do shapes[ name ] = weight end
		end
	end
	return hidden, materials, shapes
end

-- Puts bodygroups and materials on an entity that has a model of the build. Materials are up to every player's own game:
-- from the server they would also reach those who see another model, or who do not have the files yet.
function Sona.Dress( ent, id, active )
	local build = Sona.Builds[ id ]
	local hidden, materials = Sona.Combine( build, active )
	local hiddenSlots = {}
	for i, part in ipairs( build.parts ) do
		local isHidden = hidden[ i - 1 ] or false
		for name, shown in pairs( part.groups or {} ) do
			local group = ent:FindBodygroupByName( name )
			if group >= 0 then ent:SetBodygroup( group, isHidden and 1 - shown or shown ) end
		end
		if part.slot then hiddenSlots[ part.slot ] = isHidden end
	end
	if SERVER then return end
	local folder = "models/sona/" .. id .. "/"
	for i, path in ipairs( ent:GetMaterials() ) do
		local slot = string.GetFileFromFilename( path )
		local swap = materials[ build.slots[ slot ] ]
		ent:SetSubMaterial( i - 1, hiddenSlots[ slot ] and folder .. "hidden" or swap and folder .. "m" .. swap or nil )
	end
end

-- How far to raise the pelvis, which is `height` above the ground now. Animations place it for the game's own characters,
-- and the model only moves it down by a fixed way. A small avatar would sink into the ground when it crouches.
function Sona.Lift( build, height )
	return ( 1 - build.hips.avatar / build.hips.game ) * ( build.hips.avatar - height )
end

-- The toggles of a build as digits. `chosen` holds the player's own choices by name.
function Sona.ToggleDigits( build, chosen )
	local digits = {}
	for i, toggle in ipairs( build.toggles ) do
		local on = toggle.on
		if chosen and chosen[ toggle.name ] ~= nil then on = chosen[ toggle.name ] end
		digits[ i ] = on and "1" or "0"
	end
	return table.concat( digits )
end

-- The looks of a corpse: the toggles stay and only the reactions to death are left.
function Sona.DeadDigits( build, active )
	local digits = { string.sub( active, 1, #build.toggles ) }
	for _, reaction in ipairs( build.reactions ) do
		table.insert( digits, reaction.on == "dead" and "1" or "0" )
	end
	return table.concat( digits )
end

-- The toggle wheel. Holding the key, pointing and letting go switches one thing. Clicks switch as many as you like, and a short
-- press keeps the wheel open. The avatar in the middle tries on what the mouse points at.
-- It looks and works as in crates/sona-native/src/wheel.rs, which does the same for other games.

-- Parts of the wheel's radius, which is a third of the screen's height.
local RING, LIFT, GAP, REST, NAMES, HINT = 0.68, 0.026, 0.045, 0.22, 0.8, 0.97
-- Half the thickness of an arc, and the thickness of the line around a hollow one.
local ON, OFF, POINTED, LINE = 0.017, 0.0045, 0.03, 0.011
-- Straight pieces in a full ring and in the round end of an arc.
local RING_STEPS, END_STEPS = 120, 8
local PLACES = 10
-- Whoever lets go sooner wants the wheel to stay.
local TAP = 0.25
local TURN = 2 * math.pi
local DARKNESS, DIM = Color( 0, 0, 0, 115 ), Color( 185, 185, 185 )
local white = Material( "vgui/white" )
local key = CreateClientConVar( "sona_wheel_key", tostring( KEY_J ), true, false, "Key that opens Sona's toggle wheel." )
-- What happens for as long as something lasts, not just once.
local STATES = { dead = true, lowHealth = true, burning = true, sleeping = true }
local wheel

local function phrase( key )
	return language.GetPhrase( "sona.wheel." .. key )
end

-- Draws an arc with round ends. `profile` lists distances from its middle line, outside first, each with an opacity.
-- Between them the opacity changes evenly, which makes the edges smooth.
local function drawArc( middle, reach, radius, profile )
	-- Every point of the outline is a place on the middle line and the direction that leads outwards from there.
	local points, steps = {}, math.ceil( RING_STEPS * reach / math.pi )
	for side = 0, 1 do
		local from, out = middle + ( 2 * side - 1 ) * reach, side * math.pi
		for i = 0, steps do
			local at = from + ( 1 - 2 * side ) * 2 * reach * i / steps
			table.insert( points, { at, at + out } )
		end
		local last = points[ #points ]
		for i = 1, END_STEPS do table.insert( points, { last[ 1 ], last[ 2 ] + math.pi * i / END_STEPS } ) end
	end
	local function corner( point, edge )
		local x = math.sin( point[ 1 ] ) * radius + math.sin( point[ 2 ] ) * edge[ 1 ]
		local y = math.cos( point[ 1 ] ) * radius + math.cos( point[ 2 ] ) * edge[ 1 ]
		mesh.Position( Vector( ScrW() / 2 + x * ScrH() / 3, ScrH() / 2 - y * ScrH() / 3, 0 ) )
		mesh.Color( 255, 255, 255, edge[ 2 ] * 255 )
		mesh.AdvanceVertex()
	end
	render.SetMaterial( white )
	for i = 2, #profile do
		mesh.Begin( MATERIAL_TRIANGLE_STRIP, 2 * #points - 2 )
		for _, point in ipairs( points ) do
			corner( point, profile[ i ] )
			corner( point, profile[ i - 1 ] )
		end
		mesh.End()
	end
end

local function drawToggle( angle, count, name, isOn, isPointed )
	local half = isPointed and POINTED or isOn and ON or OFF
	local radius, opacity = RING + ( isPointed and LIFT or 0 ), isPointed and 1 or isOn and 0.92 or 0.55
	local soft = 1.5 / ScrH()
	local profile = { { half + soft, 0 }, { half - soft, opacity }, { 0, opacity } }
	if isPointed and not isOn then profile[ 3 ], profile[ 4 ] = { half - LINE + soft, opacity }, { half - LINE - soft, 0 } end
	drawArc( angle, count > 1 and math.pi / count - math.asin( ( GAP + half ) / radius ) or math.pi, radius, profile )

	local across, up = math.sin( angle ) * NAMES * ScrH() / 3, math.cos( angle ) * NAMES * ScrH() / 3
	local align = math.abs( math.sin( angle ) ) < 0.1 and TEXT_ALIGN_CENTER or across > 0 and TEXT_ALIGN_LEFT or TEXT_ALIGN_RIGHT
	local font, color = isPointed and "SonaPointed" or "SonaWheel", ( isOn or isPointed ) and color_white or DIM
	draw.SimpleText( name, font, ScrW() / 2 + across, ScrH() / 2 - up, color, align, TEXT_ALIGN_CENTER )
end

-- The place that the mouse points at, from zero at the top, clockwise. Nothing close to the middle.
local function pointedAt( count )
	local x, y = input.GetCursorPos()
	x, y = x - ScrW() / 2, y - ScrH() / 2
	if x * x + y * y < ( REST * ScrH() / 3 ) ^ 2 then return end
	return math.floor( math.atan2( x, -y ) / TURN * count + 0.5 ) % count
end

-- Everything that the worn avatar offers. Groups open one by one only if the ring would be too full.
local function entries()
	local build = Sona.Own and Sona.Builds[ Sona.Own.id ]
	if not build then return {} end
	local digits, active = Sona.Toggles(), Sona.ActiveLooks( LocalPlayer(), Sona.Own.id )
	local reactions, known = { kind = "open", name = phrase( "reactions" ), entries = {} }, {}
	for i, reaction in ipairs( build.reactions ) do
		local event = reaction.on .. ( reaction.tier == "small" and " small" or "" )
		-- Avatars from before their reactions had names have none here.
		if reaction.name and not known[ event ] then
			known[ event ] = true
			local place = #build.toggles + i
			local isOn = STATES[ reaction.on ] and string.sub( active, place, place ) == "1"
			table.insert( reactions.entries, { kind = "reaction", name = reaction.name, number = i, on = isOn } )
		end
	end
	local sizes, groups, list = {}, {}, {}
	for _, toggle in ipairs( build.toggles ) do sizes[ toggle.group ] = ( sizes[ toggle.group ] or 0 ) + 1 end
	local isFull = #build.toggles + math.min( #reactions.entries, 1 ) > PLACES
	for i, toggle in ipairs( build.toggles ) do
		local entry = { kind = "toggle", name = toggle.name, number = i, on = string.sub( digits, i, i ) == "1" }
		local group = toggle.group
		if isFull and group ~= "" and sizes[ group ] > 1 then
			if not groups[ group ] then
				groups[ group ] = { kind = "open", name = group, entries = {} }
				table.insert( list, groups[ group ] )
			end
			table.insert( groups[ group ].entries, entry )
		else
			table.insert( list, entry )
		end
	end
	if #reactions.entries > 0 then table.insert( list, reactions ) end
	return list
end

-- What is on the ring now, clockwise from the top, and the name of the opened group.
local function places()
	local inside, title = entries(), nil
	for _, i in ipairs( wheel.path ) do
		if not inside[ i ] or not inside[ i ].entries then return {} end
		inside, title = inside[ i ].entries, inside[ i ].name
	end
	local isInside = #wheel.path > 0
	local room = isInside and PLACES - 1 or PLACES
	if #inside > room then room = room - 1 end
	wheel.pages = math.max( math.ceil( #inside / room ), 1 )
	wheel.page = wheel.page % wheel.pages
	local list = {}
	if isInside then table.insert( list, { kind = "back", name = phrase( "back" ) } ) end
	for i = wheel.page * room + 1, math.min( ( wheel.page + 1 ) * room, #inside ) do
		inside[ i ].place = i
		table.insert( list, inside[ i ] )
	end
	if wheel.pages > 1 then table.insert( list, { kind = "more", name = phrase( "more" ) } ) end
	return list, title
end

-- All looks as digits, as if the player had clicked on `pointed`, or as they are when that is `done`.
local function tryOn( pointed, done )
	local build, digits = Sona.Builds[ Sona.Own.id ], {}
	for i, toggle in ipairs( build.toggles ) do
		local isOn = string.sub( Sona.Toggles(), i, i ) == "1"
		if pointed and pointed.kind == "toggle" and not done then
			local other = build.toggles[ pointed.number ]
			if i == pointed.number then
				isOn = not isOn
			elseif not pointed.on and toggle.group ~= "" and toggle.group == other.group then
				isOn = false
			end
		end
		digits[ i ] = isOn and "1" or "0"
	end
	for i, reaction in ipairs( build.reactions ) do
		local isShown = pointed and pointed.kind == "reaction" and pointed.number == i
		table.insert( digits, isShown and ( not STATES[ reaction.on ] or pointed.on == done ) and "1" or "0" )
	end
	return table.concat( digits )
end

local function effect( pointed )
	if not pointed then return end
	if pointed.kind == "toggle" or pointed.on then return phrase( pointed.on and "off" or "on" ) end
	return phrase( pointed.kind == "reaction" and "play" or pointed.kind )
end

local function paint( self, w, h )
	local list, title = places()
	if #list == 0 then return end
	local place = pointedAt( #list )
	-- After a click the avatar shows what came of it, until the mouse points at something else.
	if place ~= self.place then self.done = false end
	self.place, self.pointed = place, place and list[ place + 1 ]
	surface.SetDrawColor( DARKNESS )
	surface.DrawRect( 0, 0, w, h )
	for i, entry in ipairs( list ) do
		local name = entry.kind == "open" and entry.name .. " ›" or entry.name
		drawToggle( TURN * ( i - 1 ) / #list, #list, name, entry.on, entry == self.pointed )
	end
	local function write( text, y, color )
		draw.SimpleText( text, "SonaWheel", w / 2, h / 2 + y * h / 3, color, TEXT_ALIGN_CENTER, TEXT_ALIGN_CENTER )
	end
	if self.pages > 1 then title = string.format( "%s   %d / %d", title or "", self.page + 1, self.pages ) end
	if title then write( title, -HINT, color_white ) end
	write( effect( self.pointed ) or "", HINT, color_white )
	write( #self.path > 0 and phrase( "right" ) or not self.stays and not self.acted and phrase( "click" ) or "", HINT + 0.1, DIM )
	self.preview:Wear( Sona.Own.id, tryOn( self.pointed, self.done ) )
end

local function close()
	if IsValid( wheel ) then wheel:Remove() end
	wheel = nil
end

-- Returns false when there is nothing to go back to.
local function back()
	wheel.acted, wheel.page = true, 0
	return table.remove( wheel.path ) ~= nil
end

-- Does what the pointed place says. Returns whether it leads to other places.
local function press()
	local entry = wheel.pointed
	wheel.acted = true
	if not entry then return end
	surface.PlaySound( "ui/buttonclick.wav" )
	wheel.done = entry.kind == "toggle" or entry.kind == "reaction"
	if entry.kind == "toggle" then
		Sona.Toggle( entry.name, not entry.on )
	elseif entry.kind == "reaction" then
		Sona.Play( entry.number )
	elseif entry.kind == "more" then
		wheel.page = wheel.page + 1
		return true
	elseif entry.kind == "back" then
		return back()
	else
		table.insert( wheel.path, entry.place )
		wheel.page = 0
		return true
	end
end

local function open()
	if wheel or #entries() == 0 then return end
	for name, size in pairs( { SonaWheel = 0.03, SonaPointed = 0.038 } ) do
		surface.CreateFont( name, { font = "Roboto", weight = 500, size = ScrH() * size, extended = true, shadow = true } )
	end
	wheel = vgui.Create( "EditablePanel" )
	wheel.path, wheel.page, wheel.pages, wheel.done, wheel.opened, wheel.Paint = {}, 0, 1, false, RealTime(), paint
	wheel.OnMouseWheeled = function( self, delta ) self.page, self.done = self.page - delta, false end
	wheel.OnMousePressed = function( _, button )
		if button == MOUSE_LEFT then press() end
		if button == MOUSE_RIGHT and not back() then close() end
	end
	wheel:SetSize( ScrW(), ScrH() )
	wheel:MakePopup()
	-- The player keeps walking.
	wheel:SetKeyboardInputEnabled( false )
	wheel.preview = Sona.AddPreview( wheel )
	wheel.preview:SetSize( ScrH() / 3, ScrH() / 3 )
	wheel.preview:Center()
	wheel.preview:SetMouseInputEnabled( false )
	input.SetCursorPos( ScrW() / 2, ScrH() / 2 )
end

local function release()
	if wheel.stays then return end
	wheel.stays = not wheel.pointed and not wheel.acted and RealTime() - wheel.opened < TAP
	-- Whoever lets go on a way to somewhere else wants to go there.
	if not wheel.stays and not wheel.acted then wheel.stays = press() end
	if not wheel.stays then close() end
end

local wasDown = false
hook.Add( "Think", "Sona.Wheel", function()
	local isDown = key:GetInt() > 0 and input.IsButtonDown( key:GetInt() )
	if wheel and ( #entries() == 0 or gui.IsGameUIVisible() ) then
		-- Escape closes the wheel and not the game.
		gui.HideGameUI()
		close()
	end
	if isDown == wasDown then return end
	wasDown = isDown
	if not isDown then
		if wheel then release() end
	elseif wheel then
		close()
	elseif not gui.IsGameUIVisible() and not vgui.CursorVisible() then
		open()
	end
end )

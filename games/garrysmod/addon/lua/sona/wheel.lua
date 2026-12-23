-- The toggle wheel: hold a key, point at a toggle, let go. The avatar in the middle tries on what the mouse points at.
-- The ring has the same shape and sizes as in crates/sona-native/src/wheel.rs, which draws it for other games.

-- Parts of the wheel's radius, which is a third of the screen's height.
local RING, LIFT, GAP, REST, NAMES, HINT = 0.68, 0.026, 0.045, 0.22, 0.8, 0.97
-- Half the thickness of an arc, and the thickness of the line around a hollow one.
local ON, OFF, POINTED, LINE = 0.017, 0.0045, 0.03, 0.011
-- Straight pieces in a full ring and in the round end of an arc.
local RING_STEPS, END_STEPS = 120, 8
local PLACES = 10
local TURN = 2 * math.pi
local DARKNESS, DIM = Color( 0, 0, 0, 115 ), Color( 185, 185, 185 )
local white = Material( "vgui/white" )
local key = CreateClientConVar( "sona_wheel_key", tostring( KEY_J ), true, false, "Key that opens Sona's toggle wheel." )
local wheel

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

local function toggles()
	local build = Sona.Own and Sona.Builds[ Sona.Own.id ]
	return build and build.toggles or {}
end

local function paint( self, w, h )
	local all = toggles()
	local before, pages = self.page * PLACES, math.ceil( #all / PLACES )
	local count = math.min( PLACES, #all - before )
	local place = count > 0 and pointedAt( count )
	self.pointed = place and before + place + 1
	if count <= 0 then return end
	surface.SetDrawColor( DARKNESS )
	surface.DrawRect( 0, 0, w, h )
	local digits, tried, hint = Sona.Toggles(), "", pages > 1 and "sona.wheel.more" or "sona.wheel.nothing"
	for i, toggle in ipairs( all ) do
		local isOn, isPointed = string.sub( digits, i, i ) == "1", i == self.pointed
		if i > before and i <= before + count then
			drawToggle( TURN * ( i - before - 1 ) / count, count, toggle.name, isOn, isPointed )
		end
		if isPointed then hint = isOn and "sona.wheel.off" or "sona.wheel.on" end
		tried = tried .. ( isOn ~= isPointed and "1" or "0" )
	end
	hint = language.GetPhrase( hint )
	if pages > 1 then hint = string.format( "%s   %d / %d", hint, self.page + 1, pages ) end
	draw.SimpleText( hint, "SonaWheel", w / 2, h / 2 + HINT * h / 3, DIM, TEXT_ALIGN_CENTER, TEXT_ALIGN_CENTER )
	self.preview:Wear( Sona.Own.id, tried )
end

local function open()
	if wheel or #toggles() == 0 then return end
	for name, size in pairs( { SonaWheel = 0.03, SonaPointed = 0.038 } ) do
		surface.CreateFont( name, { font = "Roboto", weight = 500, size = ScrH() * size, extended = true, shadow = true } )
	end
	wheel = vgui.Create( "EditablePanel" )
	wheel.page, wheel.Paint = 0, paint
	wheel.OnMouseWheeled = function( self, delta ) self.page = ( self.page - delta ) % math.ceil( #toggles() / PLACES ) end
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

local function close()
	if not wheel then return end
	local i, toggle = wheel.pointed, toggles()[ wheel.pointed ]
	wheel:Remove()
	wheel = nil
	if not toggle then return end
	Sona.Toggle( toggle.name, string.sub( Sona.Toggles(), i, i ) == "0" )
	surface.PlaySound( "ui/buttonclick.wav" )
end

local wasDown = false
hook.Add( "Think", "Sona.Wheel", function()
	local isDown = key:GetInt() > 0 and input.IsButtonDown( key:GetInt() )
	if isDown == wasDown then return end
	wasDown = isDown
	if not isDown then
		close()
	elseif not gui.IsGameUIVisible() and not vgui.CursorVisible() then
		open()
	end
end )

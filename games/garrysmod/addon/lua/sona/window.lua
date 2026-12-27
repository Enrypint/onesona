-- The avatar window: a list, a preview that turns, the toggles and the options. Opens from the context menu or with
-- the console command "sona".

local ROW = 64
local PAD = 6

local function phrase( key )
	return language.GetPhrase( "sona." .. key )
end

-- Up to two first letters, for avatars that are not converted yet and so have no picture.
local function initials( name )
	local letters = ""
	for word in string.gmatch( name, "%S+" ) do letters = letters .. utf8.sub( word, 1, 1 ) end
	return string.upper( utf8.sub( letters, 1, 2 ) )
end

local BADGES = { working = "icon16/hourglass.png", waiting = "icon16/hourglass.png", failed = "icon16/exclamation.png" }

function Sona.AddIcon( parent, avatar, size )
	local latest, icon = Sona.Latest[ avatar.id ], nil
	if latest and Sona.Mount( latest.id ) then
		icon = vgui.Create( "SpawnIcon", parent )
		icon:SetModel( Sona.Model( latest.id, "body" ) )
	else
		icon = vgui.Create( "DButton", parent )
		icon:SetFont( "DermaLarge" )
		icon:SetText( initials( avatar.name ) )
	end
	icon:SetSize( size, size )
	icon:SetTooltip( avatar.name )
	local badge = BADGES[ Sona.Status( avatar ) ]
	if badge then
		local image = vgui.Create( "DImage", icon )
		image:SetImage( badge )
		image:SetSize( 16, 16 )
		image:SetPos( size - 20, 4 )
	end
	return icon
end

local function addRow( list, avatar, worn )
	local row = list:Add( "DButton" )
	row:Dock( TOP )
	row:DockMargin( 0, 0, 0, 2 )
	row:SetTall( ROW + 4 )
	row:SetText( "" )
	row:SetIsToggle( true )
	row:SetToggle( avatar.id == worn )
	row:SetEnabled( not avatar.error )
	row.DoClick = function() Sona.Wear( avatar.id ) end
	if avatar.id ~= "" then
		local icon = Sona.AddIcon( row, avatar, ROW )
		icon:SetPos( 2, 2 )
		icon:SetMouseInputEnabled( false )
	end
	local name = vgui.Create( "DLabel", row )
	name:Dock( FILL )
	name:DockMargin( avatar.id == "" and PAD or ROW + PAD * 2, 0, PAD, 0 )
	name:SetDark( true )
	name:SetWrap( true )
	local status = avatar.id ~= "" and Sona.Status( avatar )
	local below = avatar.error or Sona.Failures[ avatar.id ]
		or ( status == "working" or status == "waiting" ) and phrase( status )
		or table.concat( avatar.authors or {}, ", " )
	name:SetText( avatar.name .. "\n" .. below )
end

local function fillList( list )
	list:Clear()
	local worn = Sona.State.settings.avatar
	addRow( list, { id = "", name = phrase( "none" ) }, worn )
	for _, avatar in ipairs( Sona.State.avatars ) do addRow( list, avatar, worn ) end
	local folder = list:Add( "DButton" )
	folder:Dock( TOP )
	folder:DockMargin( 0, PAD, 0, 0 )
	folder:SetText( "#sona.copy_folder" )
	folder:SetTooltip( Sona.State.folder )
	folder:SetIcon( "icon16/folder.png" )
	folder.DoClick = function() SetClipboardText( Sona.State.folder ) end
end

Sona.CAMERA_FOV = 36

-- The place, relative to the avatar's feet, and the direction of a camera that shows an avatar of this height from the front.
function Sona.Camera( height )
	local origin = Vector( height * 1.9, 0, height * 0.6 )
	-- There is more room below than above, for the feet of an avatar that crouches.
	return origin, ( Vector( 0, 0, height * 0.47 ) - origin ):Angle()
end

-- A panel that shows a build with the toggles of your choice.
function Sona.AddPreview( parent )
	local preview = vgui.Create( "DModelPanel", parent )
	preview:SetFOV( Sona.CAMERA_FOV )
	preview.LayoutEntity = function( self ) self:RunAnimation() end
	preview.Wear = function( self, id, digits )
		if self.id ~= id or not IsValid( self.Entity ) then
			self:SetModel( Sona.Model( id, "body" ) )
			self.id = id
			local idle = self.Entity:LookupSequence( "idle_all_01" )
			if idle > 0 then self.Entity:ResetSequence( idle ) end
			local _, top = self.Entity:GetModelBounds()
			local origin, angle = Sona.Camera( top.z )
			self:SetCamPos( origin )
			self:SetLookAng( angle )
		end
		Sona.Track( self.Entity, id, digits )
	end
	return preview
end

-- What others see of the worn avatar.
local function sharing()
	local avatar = Sona.Find( Sona.Own.avatar )
	if avatar and avatar.isPrivate then return "#sona.private" end
	if Sona.State.relay == "" and Sona.State.settings.online then return "#sona.friends_only" end
	if Sona.Relay() == "" then return "#sona.no_relay" end
	local state, reason = Sona.Sharing()
	if state == "failed" then return string.format( phrase( "share_failed" ), reason ) end
	return state == "done" and "#sona.shared" or state == "working" and "#sona.sharing" or ""
end

-- The conversion that is running, or else how the worn avatar is doing.
local function addProgress( parent )
	local panel = vgui.Create( "DPanel", parent )
	panel:Dock( BOTTOM )
	panel:DockPadding( PAD, PAD, PAD, PAD )
	panel:SetTall( 58 )
	local label = vgui.Create( "DLabel", panel )
	label:Dock( TOP )
	label:SetDark( true )
	local cancel = vgui.Create( "DButton", panel )
	cancel:Dock( RIGHT )
	cancel:DockMargin( PAD, 2, 0, 0 )
	cancel:SetText( "#sona.cancel" )
	cancel.DoClick = function() sona.cancel() end
	local bar = vgui.Create( "DProgress", panel )
	bar:Dock( FILL )
	bar:DockMargin( 0, 2, 0, 0 )
	panel.Refresh = function()
		local isWorking = Sona.IsBusy()
		bar:SetVisible( isWorking )
		cancel:SetVisible( isWorking )
		label:SetText( Sona.Failures[ Sona.State.settings.avatar ] or Sona.Own and sharing() or "" )
		local text, done = nil, 0
		if isWorking then text, done = Sona.Progress() end
		if text then
			label:SetText( text )
			bar:SetFraction( done )
		end
		label:SetTooltip( label:GetText() )
	end
	return panel
end

local function fillToggles( list )
	list:Clear()
	local build = Sona.Own and Sona.Builds[ Sona.Own.id ]
	if not build or #build.toggles == 0 then
		list:Help( "#sona.no_toggles" )
		return
	end
	local digits = Sona.Toggles()
	for i, toggle in ipairs( build.toggles ) do
		local box = vgui.Create( "DCheckBoxLabel", list )
		box:SetText( toggle.name )
		box:SetDark( true )
		box:SetChecked( string.sub( digits, i, i ) == "1" )
		box.OnChange = function( _, on ) Sona.Toggle( toggle.name, on ) end
		list:AddItem( box )
	end
end

local function addSlider( list, text, from, to, decimals, value, save )
	local slider = vgui.Create( "DNumSlider", list )
	slider:SetText( text )
	slider:SetDark( true )
	slider:SetMinMax( from, to )
	slider:SetDecimals( decimals )
	slider:SetValue( value )
	slider.OnValueChanged = function( _, now )
		-- Dragging reports every pixel. Only the place where it stops is worth saving.
		timer.Create( "Sona." .. text, 0.3, 1, function() save( math.Round( now, decimals ) ) end )
	end
	list:AddItem( slider )
end

local function fillOptions( list )
	list:Clear()
	local options, settings = Sona.State.options, Sona.State.settings
	for _, name in ipairs( { "ownProportions", "springs", "hands", "npcs", "decals" } ) do
		local box = vgui.Create( "DCheckBoxLabel", list )
		box:SetText( "#sona.option." .. name )
		box:SetTooltip( "#sona.option." .. name .. ".help" )
		box:SetDark( true )
		box:SetChecked( options[ name ] )
		box.OnChange = function( _, on ) Sona.Set( { games = { garrysmod = { [ name ] = on } } } ) end
		list:AddItem( box )
	end
	local height = list:ComboBox( "#sona.height" )
	for _, choice in ipairs( { "own", "game" } ) do
		height:AddChoice( "#sona.height." .. choice, choice, choice == settings.height )
	end
	height.OnSelect = function( _, _, _, choice ) Sona.Set( { height = choice } ) end
	local size = list:ComboBox( "#sona.texture_size" )
	size:SetSortItems( false )
	for _, side in ipairs( { 512, 1024, 2048, 4096 } ) do size:AddChoice( side .. " px", side, side == settings.maxTexture ) end
	size.OnSelect = function( _, _, _, side ) Sona.Set( { maxTexture = side } ) end
	list:Help( "#sona.convert_again" )

	local corner, percent = Sona.DollOptions()
	local doll = list:ComboBox( "#sona.doll" )
	doll:SetSortItems( false )
	doll:AddChoice( "#sona.doll.off", nil, not corner )
	for _, choice in ipairs( { "topLeft", "topRight", "bottomLeft", "bottomRight" } ) do
		doll:AddChoice( "#sona.doll." .. choice, choice, choice == corner )
	end
	doll.OnSelect = function( _, _, _, choice )
		Sona.Set( { games = { garrysmod = { doll = choice ~= nil, dollCorner = choice } } } )
	end
	addSlider( list, "#sona.doll.size", 15, 80, 0, percent, function( now )
		Sona.Set( { games = { garrysmod = { dollSize = now } } } )
	end )

	addSlider( list, "#sona.volume", 0, 1, 2, settings.volume, function( volume ) Sona.Set( { volume = volume } ) end )
	local others = vgui.Create( "DCheckBoxLabel", list )
	others:SetText( "#sona.show_others" )
	others:SetDark( true )
	others:SetChecked( settings.showOthers )
	others.OnChange = function( _, on ) Sona.Set( { showOthers = on } ) end
	list:AddItem( others )
	local online = vgui.Create( "DCheckBoxLabel", list )
	online:SetText( "#sona.relay" )
	online:SetDark( true )
	online:SetChecked( settings.online )
	online.OnChange = function( _, on ) Sona.Set( { online = on } ) end
	list:AddItem( online )

	local label = vgui.Create( "DLabel", list )
	label:SetText( "#sona.wheel_key" )
	label:SetDark( true )
	local key = vgui.Create( "DBinder", list )
	key:SetConVar( "sona_wheel_key" )
	list:AddItem( label, key )

end

local function addForm( sheet, title, icon, fill )
	local scroll = vgui.Create( "DScrollPanel", sheet )
	local form = scroll:Add( "DForm" )
	form:Dock( TOP )
	form:SetName( title )
	sheet:AddSheet( title, scroll, icon )
	return function() fill( form ) end
end

function Sona.FillWindow( window )
	if not Sona.HasModule then
		local label = vgui.Create( "DLabel", window )
		label:Dock( FILL )
		label:DockMargin( 24, 0, 24, 0 )
		label:SetWrap( true )
		label:SetText( jit.arch == "x64" and "#sona.no_module" or "#sona.no_module.x86" )
		return
	end
	local list = vgui.Create( "DScrollPanel", window )
	list:Dock( LEFT )
	list:SetWide( 260 )
	list:DockMargin( 0, 0, PAD, 0 )
	local sheet = vgui.Create( "DPropertySheet", window )
	sheet:Dock( FILL )
	local first = vgui.Create( "DPanel", sheet )
	first:SetPaintBackground( false )
	sheet:AddSheet( "#sona.avatar", first, "icon16/user.png" )
	local progress = addProgress( first )
	if GAMEMODE.IsSandboxDerived then
		local view = vgui.Create( "DCheckBoxLabel", first )
		view:Dock( BOTTOM )
		view:DockMargin( PAD, PAD, PAD, PAD )
		view:SetText( "#sona.third_person" )
		view:SetDark( true )
		view:SetConVar( "sona_thirdperson" )
	end
	local preview = Sona.AddPreview( first )
	preview:Dock( FILL )
	preview.LayoutEntity = function( self, ent )
		ent:SetAngles( Angle( 0, RealTime() * 30 % 360, 0 ) )
		self:RunAnimation()
	end
	local toggles = addForm( sheet, "#sona.toggles", "icon16/tick.png", fillToggles )
	local options = addForm( sheet, "#sona.options", "icon16/wrench.png", fillOptions )
	options()

	Sona.Window = window
	local seen
	local function refresh()
		progress.Refresh()
		local statuses = {}
		for i, avatar in ipairs( Sona.State.avatars ) do statuses[ i ] = Sona.Status( avatar ) end
		-- Rebuilding a list under the mouse would swallow clicks, so that happens only when it says something new.
		local now = util.TableToJSON( {
			Sona.State.avatars, Sona.State.settings.avatar, Sona.Own and Sona.Own.id or "", Sona.Latest, statuses,
		} )
		if now ~= seen then
			seen = now
			fillList( list )
			toggles()
		end
		local isWorn = Sona.Own ~= nil and Sona.Own.avatar == Sona.State.settings.avatar
		preview:SetVisible( isWorn )
		if isWorn then preview:Wear( Sona.Own.id, Sona.Toggles() ) end
	end
	refresh()
	hook.Add( "SonaChanged", window, refresh )
end

list.Set( "DesktopWindows", "Sona", {
	title = "Sona",
	icon = "icon64/sona.png",
	width = 820,
	height = 600,
	onewindow = true,
	init = function( _, window )
		window:SetTitle( "Sona" )
		Sona.FillWindow( window )
	end,
} )

concommand.Add( "sona", function()
	local window = vgui.Create( "DFrame" )
	window:SetTitle( "Sona" )
	window:SetSize( 820, 600 )
	window:Center()
	window:MakePopup()
	Sona.FillWindow( window )
end )

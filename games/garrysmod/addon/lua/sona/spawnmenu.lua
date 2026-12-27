-- A tab in the spawn menu with all avatars as ragdolls, as friends and as foes.

local SIZE = 128
local SHADE = Color( 0, 0, 0, 180 )

local function addIcon( container, avatar, kind )
	local icon = Sona.AddIcon( container, avatar, SIZE )
	icon.DoClick = function()
		surface.PlaySound( "ui/buttonclickrelease.wav" )
		Sona.Spawn( avatar.id, kind )
	end
	local name = vgui.Create( "DLabel", icon )
	name:Dock( BOTTOM )
	name:SetTall( 22 )
	name:SetContentAlignment( 5 )
	name:SetBright( true )
	name:SetText( avatar.name )
	name.Paint = function( _, w, h )
		surface.SetDrawColor( SHADE )
		surface.DrawRect( 0, 0, w, h )
	end
	container:Add( icon )
end

local function fill( container, state )
	container:Clear()
	for _, kind in ipairs( state.options.npcs and { "ragdoll", "friend", "foe" } or { "ragdoll" } ) do
		local header = vgui.Create( "ContentHeader", container )
		header:SetText( language.GetPhrase( "sona.spawn." .. kind .. "s" ) )
		container:Add( header )
		for _, avatar in ipairs( state.avatars ) do
			if not avatar.error then addIcon( container, avatar, kind ) end
		end
	end
end

spawnmenu.AddCreationTab( "Sona", function()
	local container = vgui.Create( "ContentContainer" )
	container:SetTriggerSpawnlistChange( false )
	container.IconList:SetReadOnly( true )
	local seen
	local function refresh()
		local state = Sona.State
		if not state then return end
		local statuses = {}
		for i, avatar in ipairs( state.avatars ) do statuses[ i ] = Sona.Status( avatar ) end
		local now = util.TableToJSON( { state.avatars, state.options.npcs, statuses, Sona.Latest } )
		if now == seen then return end
		seen = now
		fill( container, state )
	end
	refresh()
	hook.Add( "SonaChanged", container, refresh )
	return container
end, "icon16/user_orange.png", 60 )

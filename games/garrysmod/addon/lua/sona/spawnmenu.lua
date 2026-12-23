-- A tab in the spawn menu with a ragdoll, a friend and a foe for every avatar.

local SIZE = 96

local function spawn( avatar, kind )
	surface.PlaySound( "ui/buttonclickrelease.wav" )
	Sona.Convert( avatar.id, function( build )
		net.Start( "sona_spawn" )
		net.WriteString( kind )
		net.WriteString( build.ticket )
		net.WriteString( Sona.ToggleDigits( Sona.Builds[ build.id ], Sona.State.settings.toggles[ avatar.id ] ) )
		net.SendToServer()
	end )
end

local function addAvatar( list, avatar )
	local category = list:Add( "DCollapsibleCategory" )
	category:Dock( TOP )
	category:SetLabel( avatar.name )
	local row = vgui.Create( "DIconLayout", category )
	row:SetSpaceX( 4 )
	row:SetBorder( 4 )
	category:SetContents( row )
	local kinds = { { "ragdoll", "icon16/user_gray.png" } }
	if Sona.State.options.npcs then
		table.insert( kinds, { "friend", "icon16/user_green.png" } )
		table.insert( kinds, { "foe", "icon16/user_red.png" } )
	end
	for _, kind in ipairs( kinds ) do
		local cell = row:Add( "Panel" )
		cell:SetSize( SIZE, SIZE + 24 )
		local icon = Sona.AddIcon( cell, avatar, SIZE )
		icon.DoClick = function() spawn( avatar, kind[ 1 ] ) end
		local label = vgui.Create( "DButton", cell )
		label:SetPos( 0, SIZE )
		label:SetSize( SIZE, 24 )
		label:SetText( "#sona.spawn." .. kind[ 1 ] )
		label:SetIcon( kind[ 2 ] )
		label.DoClick = icon.DoClick
	end
end

spawnmenu.AddCreationTab( "Sona", function()
	local list = vgui.Create( "DScrollPanel" )
	local seen
	local function refresh()
		local state = Sona.State
		local now = util.TableToJSON( { state and state.avatars, state and state.options.npcs, Sona.Latest } )
		if now == seen then return end
		seen = now
		list:Clear()
		for _, avatar in ipairs( state and state.avatars or {} ) do
			if not avatar.error then addAvatar( list, avatar ) end
		end
	end
	refresh()
	hook.Add( "SonaChanged", list, refresh )
	return list
end, "icon16/user_orange.png", 60 )

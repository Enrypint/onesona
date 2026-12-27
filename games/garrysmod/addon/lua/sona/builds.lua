-- Converted avatars: mounts them while the game runs and downloads those of other players.
--
-- A build is one .gma file, which travels packed. Its "ticket" is what others need to get it: "id:size:hash:sha256", all but
-- the id about the packed file. The relay knows it by its hash. The hash is empty when nobody uploaded it.

local MAX_SIZE = 32 * 1024 * 1024
-- The game may refuse large answers, so files arrive in pieces.
local PIECE = 2 * 1024 * 1024
local KEEP = 30 * 24 * 3600

-- What data_static/sona/<id>.json says about every mounted build, by id.
Sona.Builds = {}
-- The newest build of every avatar in the avatars folder of this computer: { id }, by the avatar's id.
Sona.Latest = util.JSONToTable( file.Read( "sona/latest.json", "DATA" ) or "" ) or {}

local relay = CreateConVar(
	"sona_relay", "https://onesona.app", FCVAR_REPLICATED, "Address of the Sona relay that passes avatars between players, or empty."
)

-- The relay of this game, or "" when there is none or this player wants none.
function Sona.Relay()
	if CLIENT and Sona.State and Sona.State.relay == "" then return "" end
	return ( string.TrimRight( relay:GetString(), "/" ) )
end

function Sona.Model( id, kind )
	return "models/sona/" .. id .. "/" .. kind .. ".mdl"
end

function Sona.ReadTicket( ticket )
	local id, size, hash, sha = string.match( ticket, "^(%x+):(%d+):(%x*):(%x+)$" )
	size = tonumber( size )
	if not id or #id ~= 16 or size > MAX_SIZE or #sha ~= 64 or ( hash ~= "" and #hash ~= 64 ) then return end
	return { id = id, size = size, hash = hash, sha = sha }
end

-- The ticket of a build that others cannot get.
function Sona.BlankTicket( id )
	return id .. ":0::" .. string.rep( "0", 64 )
end

local function readText( archive )
	local letters = {}
	for i = 1, 4096 do
		local letter = archive:Read( 1 )
		if not letter or letter == "\0" then return table.concat( letters ) end
		letters[ i ] = letter
	end
end

-- Archives come from strangers. One may only add files of its own build and never replace files of the game.
function Sona.IsSafe( path, id )
	local archive = file.Open( path, "rb", "DATA" )
	if not archive then return false end
	local safe = archive:Read( 5 ) == "GMAD\3"
	-- Steam id, time, an empty list of required content, title, description, author, version.
	archive:Skip( 17 )
	for _ = 1, 3 do readText( archive ) end
	archive:Skip( 4 )
	while safe and archive:ReadULong() ~= 0 do
		local name = readText( archive ) or ""
		local folder, rest = string.match( name, "^([%w_/]+/sona/" .. id .. ")(.+)$" )
		safe = ( folder == "models/sona/" .. id and string.match( rest, "^/[%w_%.]+$" ) )
			or ( folder == "materials/models/sona/" .. id and string.match( rest, "^/[%w_%.]+$" ) )
			or ( folder == "sound/sona/" .. id and string.match( rest, "^/[%w_%.]+$" ) )
			or name == "data_static/sona/" .. id .. ".json"
		archive:Skip( 12 )
	end
	archive:Close()
	return tobool( safe )
end

-- NPCs appear in the game's own list, so that its limits, tools and saves treat them like any other.
local function addNPCs( id, build )
	if not build.npcs then return end
	local function name( kind, english )
		return build.name .. " (" .. ( CLIENT and language.GetPhrase( "sona.spawn." .. kind ) or english ) .. ")"
	end
	list.Set( "NPC", "sona_" .. id .. "_friend", {
		Name = name( "friend", "Friendly" ), Class = "npc_citizen", Category = "Sona", Model = Sona.Model( id, "friend" ),
		KeyValues = { citizentype = 4 }, Weapons = { "weapon_smg1" },
	} )
	list.Set( "NPC", "sona_" .. id .. "_foe", {
		Name = name( "foe", "Hostile" ), Class = "npc_combine_s", Category = "Sona", Model = Sona.Model( id, "foe" ),
		Weapons = { "weapon_ar2" },
	} )
end

-- Makes a build's files part of the game and returns its description, or nil when the file is not here.
function Sona.Mount( id )
	if Sona.Builds[ id ] then return Sona.Builds[ id ] end
	-- The host of a game is server and player in one process. Mounting twice would make the model flicker.
	if not file.Exists( Sona.Model( id, "body" ), "GAME" ) then
		for _, folder in ipairs( { "sona/built/", "sona/shared/" } ) do
			local path = folder .. id .. ".gma"
			if file.Exists( path, "DATA" ) and Sona.IsSafe( path, id ) and game.MountGMA( "data/" .. path ) then break end
		end
	end
	local text = file.Read( "data_static/sona/" .. id .. ".json", "GAME" )
	local build = text and util.JSONToTable( text )
	if not build then return end
	Sona.Prepare( build )
	Sona.Builds[ id ] = build
	addNPCs( id, build )
	return build
end

local waiting = {}

local function download( ticket, done )
	local pieces, from = {}, 0
	local function nextPiece()
		HTTP( {
			url = Sona.Relay() .. "/packages/" .. ticket.hash,
			method = "GET",
			headers = { Range = "bytes=" .. from .. "-" .. math.min( from + PIECE, ticket.size ) - 1 },
			failed = function() done( false ) end,
			success = function( code, body )
				if ( code ~= 200 and code ~= 206 ) or #body == 0 then return done( false ) end
				pieces[ #pieces + 1 ] = body
				from = from + #body
				if from < ticket.size then return nextPiece() end
				local content = table.concat( pieces )
				if #content ~= ticket.size or util.SHA256( content ) ~= ticket.sha then return done( false ) end
				content = util.Decompress( content, MAX_SIZE )
				if not content or content == "" then return done( false ) end
				file.CreateDir( "sona/shared" )
				file.Write( "sona/shared/" .. ticket.id .. ".gma", content )
				done( true )
			end,
		} )
	end
	nextPiece()
end

-- Calls done( id ) once the build of a ticket is mounted, or done( nil ) when it cannot be had.
function Sona.Fetch( text, done )
	local ticket = Sona.ReadTicket( text )
	if not ticket then return done( nil ) end
	if Sona.Mount( ticket.id ) then return done( ticket.id ) end
	if ticket.hash == "" or Sona.Relay() == "" then return done( nil ) end
	if waiting[ ticket.id ] then return table.insert( waiting[ ticket.id ], done ) end
	waiting[ ticket.id ] = { done }
	download( ticket, function( complete )
		local id = complete and Sona.Mount( ticket.id ) and ticket.id or nil
		local callbacks = waiting[ ticket.id ]
		waiting[ ticket.id ] = nil
		for _, callback in ipairs( callbacks ) do callback( id ) end
	end )
end

hook.Add( "Initialize", "Sona.Builds", function()
	for _, name in ipairs( file.Find( "sona/shared/*.gma", "DATA" ) ) do
		if os.time() - file.Time( "sona/shared/" .. name, "DATA" ) > KEEP then file.Delete( "sona/shared/" .. name ) end
	end
	-- The game never lets go of what it has mounted, so older builds stay out. The module deletes them.
	for _, latest in pairs( Sona.Latest ) do Sona.Mount( latest.id ) end
end )

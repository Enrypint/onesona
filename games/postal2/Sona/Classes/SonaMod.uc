//=============================================================================
// SonaMod: the entry in the game's Mods menu. Gives avatars to the player and, if wanted, to everybody else.
//=============================================================================
class SonaMod extends P2GameMod;

event PostBeginPlay()
{
	local SonaRules Rules;

	Super.PostBeginPlay();
	Rules = Spawn(class'SonaRules');
	if (Level.Game.GameRulesModifiers == None)
		Level.Game.GameRulesModifiers = Rules;
	else
		Level.Game.GameRulesModifiers.AddGameRules(Rules);
}

function ModifyPlayer(Pawn Other)
{
	Super.ModifyPlayer(Other);
	class'SonaWearer'.static.Give(Other);
}

function ModifyNPC(Pawn Other)
{
	Super.ModifyNPC(Other);
	if (class'SonaMenu'.default.bBystanders)
		class'SonaWearer'.static.Give(Other);
}

// The console command "mutate sona" opens the menu too.
function Mutate(string Params, PlayerController Sender)
{
	if (Params ~= "sona")
		class'SonaMenu'.static.Of(Sender).Open();
	Super.Mutate(Params, Sender);
}

defaultproperties
{
	GroupName="Sona"
	FriendlyName="Sona avatars"
	Description="Play as your own avatar. F7 opens the menu."
}

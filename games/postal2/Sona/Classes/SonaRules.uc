//=============================================================================
// SonaRules: tells a killer's avatar about the kill.
//=============================================================================
class SonaRules extends GameRules;

function ScoreKill(Controller Killer, Controller Killed)
{
	local SonaWearer Wearer;

	Super.ScoreKill(Killer, Killed);
	if (Killer == None || Killer == Killed || Killer.Pawn == None)
		return;
	Wearer = class'SonaWearer'.static.Of(Killer.Pawn);
	if (Wearer != None)
		Wearer.NoticeKill();
}

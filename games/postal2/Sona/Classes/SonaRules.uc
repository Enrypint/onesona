//=============================================================================
// SonaRules: tells avatars about kills and hits.
//=============================================================================
class SonaRules extends GameRules;

function int NetDamage(int OriginalDamage, int Damage, Pawn Injured, Pawn InstigatedBy, vector HitLocation, vector Momentum,
	class<DamageType> DamageType)
{
	local SonaWearer Wearer;

	Damage = Super.NetDamage(OriginalDamage, Damage, Injured, InstigatedBy, HitLocation, Momentum, DamageType);
	Wearer = class'SonaWearer'.static.Of(Injured);
	if (Wearer != None && Damage > 0)
		Wearer.bWasHit = true;
	return Damage;
}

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

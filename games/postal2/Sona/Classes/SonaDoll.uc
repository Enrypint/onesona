//=============================================================================
// SonaDoll: an avatar standing in the menu. Its head is a second doll.
//=============================================================================
class SonaDoll extends Actor;

var SonaDoll Head;

function Show(SonaAvatar Avatar)
{
	if (Head == None)
	{
		Head = Spawn(class'SonaDoll', self);
		Head.bHidden = false;
	}
	class'SonaOutfit'.static.PutOn(self, Avatar.Body);
	LoopAnim('s_base1');
	AttachToBone(Head, 'MALE01 head');
	Head.SetRelativeLocation(class'SonaWearer'.default.HeadPlace);
	Head.SetRelativeRotation(rot(0,-16384,16384));
	class'SonaOutfit'.static.PutOn(Head, Avatar.Head);
	Head.PlayAnim('base');
}

event Destroyed()
{
	if (Head != None)
		Head.Destroy();
	Super.Destroyed();
}

defaultproperties
{
	DrawType=DT_Mesh
	RemoteRole=ROLE_None
	bHidden=true
	bUnlit=true
	bCollideActors=false
	bCollideWorld=false
	bBlockActors=false
	bBlockPlayers=false
}

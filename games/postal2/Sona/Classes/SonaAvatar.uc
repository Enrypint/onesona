//=============================================================================
// SonaAvatar: one avatar, as the converter wrote it. Every avatar package holds one object of this class.
//=============================================================================
class SonaAvatar extends Object;

var string Id, Title;
var float OwnScale;                    // Size that gives the avatar its own height instead of the Dude's.

var Mesh Body, Head;
var array<Mesh> Arms;                  // Arms for each kind of weapon skeleton, or a leg for kicks.
var array<name> ArmsBone;              // The bone of the weapon that they hang from.
var array<string> Weapons;             // Weapon meshes by name, and which arms fit them.
var array<int> WeaponArms;

var Material Nothing;                  // Hides what it is put on.
var array<Material> Materials;
var array<int> PartMaterial;           // Part number is also the skin number in every mesh.
var array<int> PartOptional;           // Hidden until a look shows it.

var array<string> Toggles;             // Looks are numbered through toggles first, then reactions.
var array<int> ToggleOn;
var array<string> Reactions;
var array<int> ReactionOn;             // What SonaWearer reports.
var array<int> ReactionTier;           // 0 for any hit, 1 small, 2 big.
var array<float> ReactionSeconds;

var array<int> EditLook;               // What looks change, in order.
var array<int> EditKind;               // 0 show part, 1 hide part, 2 swap material, 3 set shape.
var array<int> EditTarget;
var array<float> EditValue;

var array<Sound> Sounds;
var array<int> SoundLook;

var int Shapes;                        // Shapes are bones that slide. Mesh 0 is the body, 1 the head, then the arms.
var array<int> ShapeOf, ShapeMesh;
var array<name> ShapeBone;
var array<float> SlideX, SlideY, SlideZ;

var array<int> SpringMesh;             // Ears and tails.
var array<name> SpringBone;
var array<float> SpringShare;

// The arms, or the leg, for the mesh of a weapon.
function int FindArms(Mesh Weapon, int Otherwise)
{
	local int i;

	for (i = 0; i < Weapons.Length; i++)
		if (Right(string(Weapon), Len(Weapons[i])) ~= Weapons[i])
			return WeaponArms[i];
	return Otherwise;
}

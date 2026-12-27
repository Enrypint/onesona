package zombie.Lua;

import se.krka.kahlua.integration.expose.LuaJavaClassExposer;
import se.krka.kahlua.j2se.J2SEPlatform;
import se.krka.kahlua.vm.KahluaTable;

public final class LuaManager {
	public static J2SEPlatform platform;
	public static KahluaTable env;
	public static LuaManager.Exposer exposer;

	public static final class Exposer extends LuaJavaClassExposer {
	}
}

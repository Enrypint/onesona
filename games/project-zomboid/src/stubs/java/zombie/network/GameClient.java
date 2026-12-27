package zombie.network;

import java.util.List;
import java.util.function.Predicate;
import zombie.characters.IsoPlayer;

public class GameClient {
	public static boolean client;
	public static GameClient instance;

	public List<IsoPlayer> getPlayers(Predicate<IsoPlayer> a) {
		throw new AssertionError();
	}

	public IsoPlayer getPlayerByOnlineID(short a) {
		throw new AssertionError();
	}
}

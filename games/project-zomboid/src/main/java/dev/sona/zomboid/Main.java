package dev.sona.zomboid;

/** ZombieBuddy runs this before it looks for {@link Hooks}. */
public final class Main {
	private Main() {
	}

	public static void main(String[] arguments) throws ClassNotFoundException {
		for (String target : new String[] {Hooks.SLOT, Hooks.PART, Hooks.DOLL}) {
			// Listing the methods makes Java finish the class. ZombieBuddy overlooks classes that are only half loaded.
			Class.forName(target, false, Main.class.getClassLoader()).getDeclaredMethods();
		}
		Sona.expose();
	}
}

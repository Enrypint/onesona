package se.krka.kahlua.vm;

public interface KahluaTable {
	Object rawget(Object a);
	void rawset(int a, Object b);
	void rawset(Object a, Object b);
}

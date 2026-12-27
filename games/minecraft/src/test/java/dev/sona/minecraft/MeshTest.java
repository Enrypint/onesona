package dev.sona.minecraft;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class MeshTest {
	@Test
	void movesTheEdgeOfHoles() {
		assertEquals(0, Mesh.moveEdge(0, 0.75F, 0.1F));
		assertEquals(0.05F, Mesh.moveEdge(0.375F, 0.75F, 0.1F), 1e-6);
		assertEquals(0.1F, Mesh.moveEdge(0.75F, 0.75F, 0.1F), 1e-6);
		assertEquals(1, Mesh.moveEdge(1, 0.75F, 0.1F), 1e-6);
		assertEquals(1, Mesh.moveEdge(0, 0, 0.5F) * 2, 1e-6);
		assertEquals(1, Mesh.moveEdge(1, 1, 0.5F), 1e-6);
	}
}

package me.zed_0xff.zombie_buddy;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Retention(RetentionPolicy.RUNTIME)
public @interface Patch {
	String className();

	String methodName();

	@Retention(RetentionPolicy.RUNTIME)
	@interface OnEnter {
		boolean skipOn() default false;
	}

	@Retention(RetentionPolicy.RUNTIME)
	@interface OnExit {
	}

	@Retention(RetentionPolicy.RUNTIME)
	@interface This {
	}

	@Retention(RetentionPolicy.RUNTIME)
	@interface Argument {
		int value() default 0;
	}

	@Retention(RetentionPolicy.RUNTIME)
	@interface Return {
	}
}

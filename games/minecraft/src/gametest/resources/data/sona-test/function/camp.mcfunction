# A small camp to look at. North is where the camera stands, south is the cabin.
weather clear
time set 1000
gamerule send_command_feedback false
gamerule show_advancement_messages false
kill @e[type=!minecraft:player]
summon minecraft:marker ~ ~ ~ {Tags:["camp"]}

fill ~-14 ~-1 ~-14 ~14 ~-1 ~18 minecraft:grass_block
fill ~-1 ~-1 ~-8 ~1 ~-1 ~10 minecraft:dirt_path
fill ~-5 ~-1 ~8 ~-2 ~-1 ~8 minecraft:dirt_path

# The cabin
fill ~-8 ~ ~9 ~-2 ~3 ~14 minecraft:spruce_planks hollow
fill ~-8 ~4 ~9 ~-2 ~4 ~14 minecraft:spruce_planks
fill ~-8 ~5 ~10 ~-2 ~5 ~13 minecraft:spruce_planks
fill ~-8 ~6 ~11 ~-2 ~6 ~12 minecraft:spruce_planks
fill ~-8 ~ ~9 ~-8 ~3 ~9 minecraft:spruce_log
fill ~-2 ~ ~9 ~-2 ~3 ~9 minecraft:spruce_log
fill ~-8 ~ ~14 ~-8 ~3 ~14 minecraft:spruce_log
fill ~-2 ~ ~14 ~-2 ~3 ~14 minecraft:spruce_log
fill ~-7 ~1 ~9 ~-6 ~2 ~9 minecraft:glass_pane[east=true,west=true]
setblock ~-4 ~ ~9 minecraft:spruce_door[facing=south,half=lower]
setblock ~-4 ~1 ~9 minecraft:spruce_door[facing=south,half=upper]
setblock ~-3 ~2 ~8 minecraft:wall_torch[facing=north]
fill ~-9 ~4 ~8 ~-1 ~4 ~8 minecraft:dark_oak_stairs[facing=south]
fill ~-9 ~4 ~15 ~-1 ~4 ~15 minecraft:dark_oak_stairs[facing=north]
fill ~-9 ~5 ~9 ~-1 ~5 ~9 minecraft:dark_oak_stairs[facing=south]
fill ~-9 ~5 ~14 ~-1 ~5 ~14 minecraft:dark_oak_stairs[facing=north]
fill ~-9 ~6 ~10 ~-1 ~6 ~10 minecraft:dark_oak_stairs[facing=south]
fill ~-9 ~6 ~13 ~-1 ~6 ~13 minecraft:dark_oak_stairs[facing=north]
fill ~-9 ~7 ~11 ~-1 ~7 ~11 minecraft:dark_oak_stairs[facing=south]
fill ~-9 ~7 ~12 ~-1 ~7 ~12 minecraft:dark_oak_stairs[facing=north]

# Trees, a fire and what grows between them
place feature minecraft:cherry ~9 ~ ~11
place feature minecraft:fancy_oak ~4 ~ ~16
place feature minecraft:oak ~-13 ~ ~8
place feature minecraft:birch ~12 ~ ~4
setblock ~4 ~ ~6 minecraft:campfire
setblock ~5 ~ ~8 minecraft:stripped_spruce_log[axis=x]
setblock ~4 ~ ~8 minecraft:stripped_spruce_log[axis=x]
setblock ~6 ~ ~6 minecraft:stripped_spruce_log[axis=z]
setblock ~-2 ~ ~4 minecraft:spruce_fence
setblock ~-2 ~1 ~4 minecraft:lantern
setblock ~2 ~ ~9 minecraft:spruce_fence
setblock ~2 ~1 ~9 minecraft:lantern
setblock ~-3 ~ ~3 minecraft:short_grass
setblock ~-5 ~ ~5 minecraft:short_grass
setblock ~-6 ~ ~2 minecraft:short_grass
setblock ~3 ~ ~3 minecraft:short_grass
setblock ~6 ~ ~4 minecraft:short_grass
setblock ~7 ~ ~7 minecraft:short_grass
setblock ~-4 ~ ~6 minecraft:short_grass
setblock ~8 ~ ~2 minecraft:short_grass
setblock ~-9 ~ ~4 minecraft:short_grass
setblock ~2 ~ ~6 minecraft:short_grass
setblock ~-7 ~ ~7 minecraft:short_grass
setblock ~5 ~ ~3 minecraft:short_grass
setblock ~3 ~ ~12 minecraft:short_grass
setblock ~-3 ~ ~1 minecraft:short_grass
setblock ~9 ~ ~6 minecraft:short_grass
setblock ~-10 ~ ~1 minecraft:short_grass
setblock ~-3 ~ ~5 minecraft:cornflower
setblock ~6 ~ ~9 minecraft:cornflower
setblock ~-6 ~ ~6 minecraft:cornflower
setblock ~3 ~ ~5 minecraft:poppy
setblock ~-5 ~ ~3 minecraft:poppy
setblock ~7 ~ ~5 minecraft:poppy
setblock ~-4 ~ ~4 minecraft:oxeye_daisy
setblock ~2 ~ ~4 minecraft:oxeye_daisy
setblock ~8 ~ ~8 minecraft:oxeye_daisy
setblock ~-7 ~ ~4 minecraft:dandelion
setblock ~4 ~ ~4 minecraft:dandelion

# A glass basin to swim in, off to the side
fill ~20 ~-1 ~-6 ~26 ~4 ~10 minecraft:glass hollow
fill ~21 ~ ~-5 ~25 ~3 ~9 minecraft:water

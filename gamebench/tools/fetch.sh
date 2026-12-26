#!/bin/bash
# Fetches the free models that tools/pack.py builds city.pack from. Every source is locked to one version.
set -euo pipefail
cd "$1"
get() {
  local dir=$1 url=$2 sha=$3; shift 3
  [ -d "$dir/.git" ] || git init -q "$dir"
  git -C "$dir" remote add origin "$url" 2>/dev/null || true
  git -C "$dir" sparse-checkout set --no-cone "$@"
  git -C "$dir" fetch -q --depth 1 --filter=blob:none origin "$sha"
  git -C "$dir" checkout -q FETCH_HEAD
}
get gltf https://github.com/KhronosGroup/glTF-Sample-Assets 6927e3f720516e33929f0361d564a2c075f4b3d2 '/Models/CarConcept/glTF/' '/Models/CarConcept/LICENSE.md'
get rb https://github.com/microsoft/Microsoft-Rocketbox 0943055db6ec570bcef9f2c8b41c9e5467c808f9 '/LICENSE.md' '/Assets/Avatars/Professions/Police_Male_02/Export/Police_Male_02.fbx' '/Assets/Avatars/Professions/Police_Female_01/Export/Police_Female_01.fbx' '/Assets/Avatars/Professions/Police_Male_06/Export/Police_Male_06.fbx' '/Assets/Avatars/Adults/Male_Adult_20/Export/Male_Adult_20.fbx' '/Assets/Avatars/Adults/Male_Adult_10/Export/Male_Adult_10.fbx' '/Assets/Avatars/Adults/Male_Adult_07/Export/Male_Adult_07.fbx' '/Assets/Avatars/Adults/Male_Adult_13/Export/Male_Adult_13.fbx' '/Assets/Avatars/Adults/Male_Adult_01/Export/Male_Adult_01.fbx' '/Assets/Avatars/Adults/Female_Adult_08/Export/Female_Adult_08.fbx' '/Assets/Avatars/Professions/Police_Male_02/Textures/' '/Assets/Avatars/Professions/Police_Female_01/Textures/' '/Assets/Avatars/Professions/Police_Male_06/Textures/' '/Assets/Avatars/Adults/Male_Adult_20/Textures/' '/Assets/Avatars/Adults/Male_Adult_10/Textures/' '/Assets/Avatars/Adults/Male_Adult_07/Textures/' '/Assets/Avatars/Adults/Male_Adult_13/Textures/' '/Assets/Avatars/Adults/Male_Adult_01/Textures/' '/Assets/Avatars/Adults/Female_Adult_08/Textures/' '/Assets/Animations/*/m_run_neutral_01.max.fbx' '/Assets/Animations/*/m_run_fast_01.max.fbx' '/Assets/Animations/*/m_crouch_idle.max.fbx' '/Assets/Animations/*/m_idle_neutral_01.max.fbx' '/Assets/Animations/*/f_run_neutral_01.max.fbx'
get ph-models-architecture https://github.com/zuujis-cc0/polyhaven-models-architecture 06c6a289e147bc3990d1ef1138adf62ffcffb968 '/LICENSE' '/modular_urban_apartments_facade/2k/' '/modular_fire_escape/1k/' '/modular_factory_facade/2k/' '/rollershutter_door/1k/'
get ph-models-industrial-and-infrastructure https://github.com/zuujis-cc0/polyhaven-models-industrial-and-infrastructure 776f9d5712af8b4dd8244cf9b6006f5d42157de8 '/LICENSE' '/concrete_road_barrier/1k/' '/exterior_aircon_unit/1k/' '/fire_hydrant/1k/' '/utility_box_01/1k/' '/water_manhole_cover/1k/' '/modular_electricity_poles/1k/' '/modular_electric_cables/1k/'
get ph-models-lighting https://github.com/zuujis-cc0/polyhaven-models-lighting 716e50ce0bccf3f965b20b50873c5704b70fde30 '/LICENSE' '/street_lamp_01/1k/' '/street_lamp_02/1k/'
get ph-models-vehicles-and-transport https://github.com/zuujis-cc0/polyhaven-models-vehicles-and-transport 9ba3ecc2d25c0c5129c88264a329eb88f70b51f8 '/LICENSE' '/covered_car/2k/'
get ph-models-weapons https://github.com/zuujis-cc0/polyhaven-models-weapons 77c53044515ea1a10c8d2749671a3f35d82d214a '/LICENSE' '/service_pistol/1k/'
get ph-textures-asphalt-and-bitumen https://github.com/zuujis-cc0/polyhaven-textures-asphalt-and-bitumen a6078abb83dd42a754203a3df95007e2735b0159 '/LICENSE' '/asphalt_02/2k/'
get ph-textures-brick-and-block-2 https://github.com/zuujis-cc0/polyhaven-textures-brick-and-block-2 013b5fb83ffbd348e47fc11a0f5b272fee5a1bf8 '/LICENSE' '/concrete_pavement_02/2k/' '/dark_brick_wall/2k/'
get ph-textures-concrete-2 https://github.com/zuujis-cc0/polyhaven-textures-concrete-2 649af73ea794f276f17806c7ba4a4cd8b3021fe4 '/LICENSE' '/grey_plaster_02/2k/'
get ph-textures-metal https://github.com/zuujis-cc0/polyhaven-textures-metal 71e052980d6e7ef1adf83dadd58d993af5f93192 '/LICENSE' '/worn_shutter/2k/'
get ph-hdris-pure-skies https://github.com/zuujis-cc0/polyhaven-hdris-pure-skies fe4e7f18f2f4f589354a9b83a7ac3ba3b9495d6d '/LICENSE' '/table_mountain_1_puresky/table_mountain_1_puresky_2k.hdr'
get ph-models-containers-and-storage https://github.com/zuujis-cc0/polyhaven-models-containers-and-storage d89e0a55fbf5f46f4991ac72221ac9cef963e1aa '/LICENSE' '/metal_trash_can/1k/' '/trashbag/1k/' '/cardboard_box_01/1k/' '/barrel_03/1k/' '/wooden_crate_01/1k/' '/wooden_crate_02/1k/' '/planter_box_01/1k/' '/planter_box_02/1k/' '/plastic_crate_02/1k/'
get ph-models-nature-3 https://github.com/zuujis-cc0/polyhaven-models-nature-3 954e2f5d40b12fe0221e61f7bf066b8403bca296 '/LICENSE' '/pachira_aquatica_01/1k/'
get ph-models-nature-5 https://github.com/zuujis-cc0/polyhaven-models-nature-5 5a7479b151be60729601d99b05d989fd6b8006aa '/LICENSE' '/tree_small_02/1k/' '/potted_plant_04/1k/'
get ph-models-furniture https://github.com/zuujis-cc0/polyhaven-models-furniture fd6b632966e74fc85721a912077fdd70d070fc04 '/LICENSE' '/wooden_display_shelves_01/1k/' '/steel_frame_shelves_03/1k/' '/outdoor_table_chair_set_01/1k/' '/modular_street_seating/1k/' '/coffee_table_round_01/1k/' '/bar_chair_round_01/1k/' '/sofa_02/1k/' '/modern_wooden_cabinet/1k/' '/dining_chair_02/1k/' '/round_wooden_table_01/1k/' '/mid_century_lounge_chair/1k/'
get ph-models-electronics-and-appliances https://github.com/zuujis-cc0/polyhaven-models-electronics-and-appliances 95bfc12e621076280c23c01a852cec6b6af43b9e '/LICENSE' '/CashRegister_01/1k/' '/Television_01/1k/' '/boombox/1k/'
get ph-models-decor-and-art https://github.com/zuujis-cc0/polyhaven-models-decor-and-art 3f9d80e2759c8f0940d39aef55d6408c13c379e7 '/LICENSE' '/hanging_picture_frame_01/1k/' '/fancy_picture_frame_01/1k/' '/ceramic_vase_01/1k/' '/ceramic_vase_03/1k/' '/brass_vase_03/1k/'
get ph-models-food-and-kitchen https://github.com/zuujis-cc0/polyhaven-models-food-and-kitchen 33cd0a1a44cb29ec77ebee0b752dbea59383dbcc '/LICENSE' '/wine_bottles_01/1k/' '/russian_food_cans_01/1k/' '/long_life_food/1k/'

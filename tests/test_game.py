from terminal_roguelite.game import (
    advance_rooms,
    collect_materials,
    equip_material,
    new_run,
    step_run,
    view_run,
)
from terminal_roguelite.model import Controls, Vector, body_stats


def test_seeded_layout_and_idle_enemy_motion():
    run = new_run(8)
    assert view_run(run) == view_run(new_run(8))
    assert view_run(run)["enemies"] != view_run(new_run(9))["enemies"]
    start = run.room.enemies[0].position
    step_run(run, Controls())
    assert run.room.enemies[0].position != start
    assert run.position == Vector(2, 7)


def test_melee_moves_and_aims_independently():
    run = new_run(8)
    enemy = run.room.enemies[0]
    enemy.position = Vector(3.5, 7)
    step_run(run, Controls(move=Vector(0, 1), aim=Vector(1, 0), mode="melee"))
    assert run.position.x == 2
    assert run.position.y > 7
    assert enemy.hp == 14
    assert run.strike is not None
    assert not run.projectiles


def test_ranged_travels_and_hits_at_a_distance():
    run = new_run(8)
    enemy = run.room.enemies[0]
    enemy.position = Vector(7, 7)
    step_run(run, Controls(aim=Vector(1, 0), mode="ranged"))
    assert enemy.hp == 32
    assert run.projectiles
    for _ in range(10):
        step_run(run, Controls())
    assert enemy.hp == 23
    assert not run.projectiles


def test_material_find_and_drop_are_collected_once():
    run = new_run(8)
    run.position = Vector(4, 7)
    assert not equip_material(run, "torso", "iron")
    collect_materials(run)
    assert run.inventory == {"iron": 1}
    enemy = run.room.enemies[0]
    enemy.position = run.position
    enemy.hp = 0
    collect_materials(run)
    collect_materials(run)
    assert run.inventory == {"iron": 1, "wood": 1}


def test_parts_change_stats_without_healing():
    run = new_run(8)
    run.health = 53
    run.room.enemies.clear()
    run.inventory = {"iron": 1, "wood": 1, "earth": 1}
    before = body_stats(run.body)
    assert equip_material(run, "torso", "iron")
    assert equip_material(run, "legs", "wood")
    assert equip_material(run, "arms", "earth")
    after = body_stats(run.body)
    assert after.armor > before.armor
    assert after.speed > before.speed
    assert after.damage > before.damage
    assert run.health == 53
    assert run.inventory["clay"] == 3
    assert not equip_material(run, "torso", "iron")


def test_door_boss_victory_and_restart():
    run = new_run(8)
    run.position = Vector(23.5, 7)
    advance_rooms(run)
    assert run.room_index == 0
    for index in (1, 2):
        run.room.enemies.clear()
        run.position = Vector(23.5, 7)
        advance_rooms(run)
        assert run.room_index == index
        assert run.position == Vector(2, 7)
    boss = run.room.enemies[0]
    boss.cooldown = 0
    step_run(run, Controls())
    assert boss.windup > 0
    assert boss.target == run.position
    boss.hp = 0
    step_run(run, Controls())
    assert run.status == "victory"
    step_run(run, Controls(restart=True))
    assert view_run(run) == view_run(new_run(8))


def test_boss_damage_and_defeat():
    run = new_run(8)
    run.room_index = 2
    run.health = 3
    boss = run.room.enemies[0]
    boss.cooldown = 0
    for _ in range(24):
        step_run(run, Controls())
    assert run.status == "defeat"
    assert run.health == 0
    step_run(run, Controls(restart=True))
    assert run.status == "playing"


def test_diagonal_normalization_and_pillar_collision():
    run = new_run(8)
    run.position = Vector(7.5, 3)
    for _ in range(10):
        step_run(run, Controls(move=Vector(1, 0)))
    assert run.position.x <= 8
    diagonal = new_run(8)
    step_run(diagonal, Controls(move=Vector(1, 1)))
    assert abs((diagonal.position - Vector(2, 7)).length() - 5.2 / 30) < 1e-8


def test_complete_reference_run_with_loot_equipment_and_boss():
    run = new_run(8)
    for tick in range(1200):
        if run.status != "playing":
            break
        if tick < 12:
            controls = Controls(move=Vector(1, 0), mode="ranged")
        elif not run.room.enemies:
            equip = (
                ("torso", "iron")
                if run.inventory.get("iron") and run.body.torso != "iron"
                else None
            )
            controls = Controls(move=Vector(23.6, 7) - run.position, equip=equip)
        else:
            target = min(
                run.room.enemies,
                key=lambda enemy: (enemy.position - run.position).length(),
            )
            aim = target.position - run.position
            dodge = Vector(-aim.y, aim.x).unit()
            move = dodge if target.windup else Vector()
            if aim.length() < 3.2 and target.kind != "warden":
                move = aim.unit() * -0.55 + dodge
            controls = Controls(move=move, aim=aim, mode="ranged")
        step_run(run, controls)

    assert run.status == "victory"
    assert run.room_index == 2
    assert run.body.torso == "iron"
    assert run.health > 0

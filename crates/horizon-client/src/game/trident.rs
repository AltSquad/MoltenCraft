//! Tridents: `TridentItem.releaseUsing` (throw after 10 ticks, or Riptide in
//! water or rain) and `ThrownTrident` (arrow flight with 0.99 water inertia,
//! 8 damage plus Impaling, the reversed bounce off a hit, sticking, Loyalty's
//! return to the owner, pickup) with `ThrownTridentRenderer`, and Channeling's
//! lightning on a hit (`channeling.json`).
use super::{Game, view_vector};
use horizon_client::{
    collisions::{SceneCollisions, no_collision_empty},
    enchant::EffectContext,
    items::ItemStack,
    mesher::Vertex,
    mobs::{Damage, DamageKind, Who, anim::Poses},
    projectiles::ProjectileWorld,
};
use horizon_core::{
    geometry::{Aabb, Vec3, VoxelShape, traverse_blocks},
    position::BlockPos,
    random::RandomSource,
};
use horizon_world::{
    collision_context::CollisionContext,
    registry::BlockStateId,
    world_ray::{RayBlockMode, RayFluidMode, RayWorld, clip_world},
};
use std::io;

/// `Level.clip` with `ClipContext.Block.COLLIDER` and `Fluid.NONE`.
struct ColliderRays<'a, 'r> {
    scene: SceneCollisions<'a, 'r>,
    context: CollisionContext<'static>,
}
impl RayWorld for ColliderRays<'_, '_> {
    type Error = io::Error;
    type Block = BlockStateId;
    type Fluid = ();
    fn block_state(&mut self, p: BlockPos) -> io::Result<BlockStateId> {
        Ok(self.scene.world.block(p.x, p.y, p.z))
    }
    fn fluid_state(&mut self, _: BlockPos) -> io::Result<()> {
        Ok(())
    }
    fn block_shape(
        &mut self,
        state: BlockStateId,
        p: BlockPos,
        _: RayBlockMode,
    ) -> io::Result<VoxelShape> {
        let binding = self.scene.binding;
        binding
            .collision_shape_with_context(&mut self.scene, state, p, &self.context)
            .map_err(|e| io::Error::other(format!("{e:?}")))
    }
    fn interaction_shape(&mut self, _: BlockStateId, _: BlockPos) -> io::Result<VoxelShape> {
        Ok(VoxelShape::empty())
    }
    fn fluid_is_source(&mut self, _: ()) -> io::Result<bool> {
        Ok(false)
    }
    fn fluid_is_empty(&mut self, _: ()) -> io::Result<bool> {
        Ok(true)
    }
    fn fluid_is_water(&mut self, _: ()) -> io::Result<bool> {
        Ok(false)
    }
    fn fluid_shape(&mut self, _: (), _: BlockPos) -> io::Result<VoxelShape> {
        Ok(VoxelShape::empty())
    }
}

pub(super) struct ThrownTrident {
    /// The entity id a server tracks it by (0 until it is tracked).
    pub id: u32,
    pub(super) stack: ItemStack,
    pub(super) position: Vec3,
    pub(super) previous: Vec3,
    pub(super) velocity: Vec3,
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    pub(super) in_ground: bool,
    in_ground_time: u32,
    dealt_damage: bool,
    pub(super) loyalty: u32,
    pub(super) no_physics: bool,
    returning: u32,
    creative_only: bool,
    /// The entity id a server sent as its owner (the one Loyalty returns it to).
    pub(super) owner: u32,
    /// The guest that threw it (`Projectile.getOwner`); `None` for the host.
    pub(super) guest: Option<u32>,
    /// True after a hit, bounce, stick, or unstick so the LAN tracker flushes immediately.
    pub(super) needs_sync: bool,
}
impl ThrownTrident {
    /// A trident a server sent (`handleAddEntity`): placed and moved by it.
    pub(super) fn remote(id: u32, position: Vec3, yaw: f32, pitch: f32) -> Self {
        Self {
            id,
            stack: ItemStack::new("minecraft:trident", 1),
            position,
            previous: position,
            velocity: Vec3::ZERO,
            yaw,
            pitch,
            in_ground: false,
            in_ground_time: 0,
            dealt_damage: false,
            loyalty: 0,
            no_physics: false,
            returning: 0,
            creative_only: false,
            owner: 0,
            guest: None,
            needs_sync: false,
        }
    }
    /// `ThrownTrident.tick`'s Loyalty return: pulled up and towards the
    /// owner's eye.
    fn loyalty_pull(&mut self, owner_eye: Vec3) {
        let v = Vec3::new(
            owner_eye.x - self.position.x,
            owner_eye.y - self.position.y,
            owner_eye.z - self.position.z,
        );
        self.position.y += v.y * 0.015 * f64::from(self.loyalty);
        let len = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt().max(1e-9);
        let accel = 0.05 * f64::from(self.loyalty);
        self.velocity = Vec3::new(
            self.velocity.x * 0.95 + v.x / len * accel,
            self.velocity.y * 0.95 + v.y / len * accel,
            self.velocity.z * 0.95 + v.z / len * accel,
        );
    }
    /// `ThrownTrident.tick` on a server's client: it flies on by itself
    /// between the server's updates (`AbstractArrow.tick`: gravity and drag,
    /// a block holds it), and Loyalty pulls it back to its owner; only the
    /// server decides what it hits.
    pub(super) fn remote_tick(&mut self, w: &impl ProjectileWorld, owner_eye: Option<Vec3>) {
        self.previous = self.position;
        if self.in_ground_time > 4 {
            self.dealt_damage = true;
        }
        if self.loyalty > 0
            && (self.dealt_damage || self.no_physics)
            && let Some(eye) = owner_eye
        {
            self.no_physics = true;
            self.in_ground = false;
            self.loyalty_pull(eye);
        }
        if self.in_ground && !self.no_physics {
            self.in_ground_time += 1;
            return;
        }
        self.in_ground_time = 0;
        let m = self.velocity;
        let (x, z) = if self.no_physics {
            (-m.x, -m.z)
        } else {
            (m.x, m.z)
        };
        self.yaw = x.atan2(z).to_degrees() as f32;
        self.pitch = m.y.atan2(m.x.hypot(m.z)).to_degrees() as f32;
        let to = self.position.add_vector(m);
        if !self.no_physics
            && let Some((at, _, _)) = w.clip(self.position, to)
        {
            self.position = at;
            self.velocity = Vec3::ZERO;
            self.in_ground = true;
            return;
        }
        self.position = to;
        // A trident's water inertia (0.99) equals the air drag.
        self.velocity = self.velocity.scale(0.99);
        if !self.no_physics {
            self.velocity.y -= 0.05;
        }
    }
}
const HALF: f64 = 0.25;
/// The entry distance of a segment into a box, if it crosses it.
fn segment_box(from: Vec3, d: Vec3, b: Aabb) -> Option<f64> {
    let (lo, hi) = (b.min_position(), b.max_position());
    let (o, d, lo, hi) = (
        [from.x, from.y, from.z],
        [d.x, d.y, d.z],
        [lo.x, lo.y, lo.z],
        [hi.x, hi.y, hi.z],
    );
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for a in 0..3 {
        if d[a].abs() < 1e-12 {
            if o[a] < lo[a] || o[a] > hi[a] {
                return None;
            }
            continue;
        }
        let (mut ta, mut tb) = ((lo[a] - o[a]) / d[a], (hi[a] - o[a]) / d[a]);
        if ta > tb {
            std::mem::swap(&mut ta, &mut tb);
        }
        t0 = t0.max(ta);
        t1 = t1.min(tb);
    }
    (t0 <= t1).then_some(t0)
}
impl Game<'_> {
    /// `TridentItem.use`: start the throw unless one more use would break it.
    pub(super) fn use_trident(&mut self, stack: &ItemStack) -> bool {
        if &*stack.item != "minecraft:trident" {
            return false;
        }
        let max = self
            .res
            .items()
            .get(&stack.item)
            .map_or(250, |i| i.max_damage);
        let riptide = stack.enchantment_level("minecraft:riptide") > 0;
        if stack.damage + 1 >= max || (riptide && !self.in_water_or_rain()) {
            return true;
        }
        if self.using.is_none() {
            self.using = Some((self.held_slot(), 0));
        }
        true
    }
    fn in_water_or_rain(&mut self) -> bool {
        let Some(p) = &self.player else { return false };
        let (x, y, z) = (
            p.position.x.floor() as i32,
            p.position.y.floor() as i32,
            p.position.z.floor() as i32,
        );
        let water = self.res.facts().get(self.world.block(x, y, z)).fluid
            == horizon_client::blocks::Fluid::Water;
        let (at, top) = (p.position, p.bounds().max_position().y);
        water || self.in_rain(at, top)
    }
    /// The living entities a spinning player can touch this tick, for
    /// `LivingEntity.checkAutoSpinAttack` (none when not spinning).
    pub(super) fn spin_targets(&self) -> Vec<(u32, Aabb)> {
        let Some(p) = self
            .player
            .as_ref()
            .filter(|p| p.auto_spin_attack_ticks > 0)
        else {
            return Vec::new();
        };
        // A spin moves a few blocks a tick at most.
        let near = p.bounds().inflate(Vec3::new(16.0, 16.0, 16.0));
        self.mobs
            .iter()
            .filter(|m| m.alive() && m.bounds().intersects(near))
            .map(|m| (m.id, m.bounds()))
            .collect()
    }
    /// `Player.doAutoAttackOnTouch`: the touched entity takes `Player.attack`
    /// with the spin's damage; once the spin is over its damage is cleared.
    pub(super) fn end_spin_attack(&mut self, hit: Option<u32>) {
        if let Some(id) = hit
            && let Some(index) = self.mobs.iter().position(|m| m.id == id)
        {
            self.attack_mob(index);
        }
        if let Some(p) = self.player.as_mut()
            && p.auto_spin_attack_ticks <= 0
        {
            p.auto_spin_attack_dmg = 0.0;
        }
    }
    /// The `summon_entity` and `play_sound` effects of `channeling.json`: in a
    /// thunderstorm (`weather_check`) a spot that sees the sky (`can_see_sky`)
    /// gets a lightning bolt and the thunder sound.
    fn channel_lightning(&mut self, at: [f64; 3]) {
        // Level.isThundering: the thunder level, in dimensions with weather.
        if self.dim != super::Dim::Overworld || self.world.weather.levels(1.0).1 <= 0.9 {
            return;
        }
        // BlockAndLightGetter.canSeeSky: full sky light.
        let (x, y, z) = (
            at[0].floor() as i32,
            at[1].floor() as i32,
            at[2].floor() as i32,
        );
        if self.world.light(x, y, z) >> 4 != 15 {
            return;
        }
        self.spawn_bolt(at, false);
        self.trident_sound("minecraft:item.trident.thunder", at, 5.0, 1.0);
    }
    /// Play a trident sound locally and broadcast it to nearby LAN/integrated clients.
    fn trident_sound(&mut self, name: &str, at: [f64; 3], volume: f32, pitch: f32) {
        self.audio.play(name, Some(at), volume, pitch);
        if let Some(host) = &self.lan {
            host.hub.sound(name, at, volume, pitch, 7, None);
        }
    }
    /// Resolve `(feet, eye)` for the trident's owner, whether host or LAN/integrated guest.
    fn trident_owner_pos(&self, guest: Option<u32>) -> Option<(Vec3, Vec3)> {
        if let Some(conn) = guest {
            let g = self
                .lan
                .as_ref()?
                .hub
                .guests
                .iter()
                .find(|g| g.conn == conn)?;
            if g.dead || g.spectator() {
                return None;
            }
            let feet = Vec3::new(g.position[0], g.position[1], g.position[2]);
            let eye_h = if g.sneaking { 1.27 } else { 1.62 };
            return Some((feet, Vec3::new(feet.x, feet.y + eye_h, feet.z)));
        }
        let p = self.player.as_ref()?;
        if p.health.dead_or_dying() || self.spectator() {
            return None;
        }
        let eye = self.eye_position()?;
        Some((p.position, Vec3::new(eye[0], eye[1], eye[2])))
    }
    /// `minecraft:hit_block` of Channeling (`AbstractArrow.hitBlockEnchantmentEffects`):
    /// the block the trident's path first hits, if it is a lightning rod, with
    /// the hit location clamped into the block (`BlockPos.clampLocationWithin`).
    fn channel_rod_hit(&mut self, from: Vec3, velocity: Vec3) {
        let to = Vec3::new(
            from.x + velocity.x,
            from.y + velocity.y,
            from.z + velocity.z,
        );
        let mut scene = SceneCollisions {
            world: &self.world,
            binding: self.collision,
            subject: None,
        };
        // ClipContext.Block.COLLIDER with Fluid.NONE.
        let hit = traverse_blocks(from, to, 1024, |p: BlockPos| {
            let state = self.world.block(p.x, p.y, p.z);
            if self.res.facts().is_air(state) {
                return None;
            }
            let shape = self
                .collision
                .collision_shape(&mut scene, state, [p.x, p.y, p.z])
                .ok()?;
            shape.clip(from, to, p)
        });
        let Some(hit) = hit.ok().flatten() else {
            return;
        };
        let state = self.world.block(hit.block.x, hit.block.y, hit.block.z);
        if !self.res.facts().get(state).name.ends_with("lightning_rod") {
            return;
        }
        let edge = f64::from(1.0e-5f32);
        let clamp =
            |v: f64, origin: i32| v.clamp(f64::from(origin) + edge, f64::from(origin) + 1.0 - edge);
        self.channel_lightning([
            clamp(hit.location.x, hit.block.x),
            clamp(hit.location.y, hit.block.y),
            clamp(hit.location.z, hit.block.z),
        ]);
    }
    /// `TridentItem.releaseUsing`.
    pub(super) fn release_trident(&mut self, ticks: u32) {
        if ticks < 10 {
            return;
        }
        let Some(stack) = self.held().cloned() else {
            return;
        };
        let Some(eye) = self.eye_position() else {
            return;
        };
        let riptide = stack.enchantment_level("minecraft:riptide");
        let at = self
            .player
            .as_ref()
            .map(|p| [p.position.x, p.position.y, p.position.z]);
        if riptide > 0 {
            // `isInWaterOrRain() && !isPassenger()`.
            if !self.in_water_or_rain() || self.riding.is_some() {
                return;
            }
            // `hurtWithoutBreaking` and the sound belong to the server; a server's
            // client only launches.
            let server_client = self.remote.is_some();
            if !server_client {
                self.hurt_held_without_breaking(1);
            }
            // trident_spin_attack_strength: 1.5 + 0.75 per level above the first.
            let strength = 1.5 + 0.75 * (riptide as f32 - 1.0);
            let d = view_vector(self.yaw, self.pitch);
            if let Some(p) = self.player.as_mut() {
                p.velocity = Vec3::new(
                    p.velocity.x + d[0] * f64::from(strength),
                    p.velocity.y + d[1] * f64::from(strength),
                    p.velocity.z + d[2] * f64::from(strength),
                );
                // Player.startAutoSpinAttack(20, 8, stack).
                p.auto_spin_attack_ticks = 20;
                p.auto_spin_attack_dmg = 8.0;
            }
            // `player.move(SELF, (0, 1.1999999, 0))` when on the ground: the lift
            // stops at a ceiling.
            let lift = self
                .player
                .as_ref()
                .filter(|p| p.ground.on_ground)
                .map(|p| p.bounds());
            if let Some(bounds) = lift {
                let mut scene = SceneCollisions {
                    world: &self.world,
                    binding: self.collision,
                    subject: None,
                };
                let up = Vec3::new(0.0, f64::from(1.1999999f32), 0.0);
                let moved = scene.resolve(bounds, up, 0.0, true).unwrap_or(Vec3::ZERO);
                if let Some(p) = self.player.as_mut() {
                    p.position.y += moved.y;
                }
            }
            if !server_client {
                let sound = format!("minecraft:item.trident.riptide_{}", riptide.min(3));
                if let Some(pos) = at {
                    self.trident_sound(&sound, pos, 1.0, 1.0);
                } else {
                    self.audio.play(&sound, at, 1.0, 1.0);
                }
            }
            return;
        }
        // The server throws the trident.
        if self.remote.is_some() {
            return;
        }
        // hurtWithoutBreaking (Unbreaking applies), then the thrown copy.
        self.hurt_held_without_breaking(1);
        let thrown = self.held().cloned().unwrap_or(stack);
        if !self.creative {
            *self.held_mut() = None;
        }
        let start = Vec3::new(eye[0], eye[1] - 0.1, eye[2]);
        let mut projectile = horizon_client::projectiles::Projectile::new(
            horizon_client::projectiles::ProjectileKind::Snowball,
            start,
            Some(Who::Player),
        );
        let (v, on_ground) = self
            .player
            .as_ref()
            .map_or((Vec3::ZERO, true), |p| (p.velocity, p.ground.on_ground));
        projectile.shoot_from_rotation(
            &mut self.world.random,
            self.pitch,
            self.yaw,
            0.0,
            2.5,
            1.0,
            v,
            on_ground,
        );
        self.tridents.push(ThrownTrident {
            id: 0,
            loyalty: thrown.enchantment_level("minecraft:loyalty"),
            stack: thrown,
            position: start,
            previous: start,
            velocity: projectile.velocity,
            yaw: projectile.yaw,
            pitch: projectile.pitch,
            in_ground: false,
            in_ground_time: 0,
            dealt_damage: false,
            no_physics: false,
            returning: 0,
            creative_only: self.creative,
            owner: 0,
            guest: self.lan_acting,
            needs_sync: true,
        });
        self.player_projectile_shot();
        if let Some(pos) = at {
            self.trident_sound("minecraft:item.trident.throw", pos, 1.0, 1.0);
        } else {
            self.audio
                .play("minecraft:item.trident.throw", at, 1.0, 1.0);
        }
    }
    /// The thrower's `PLAYER_HURT_ENTITY` for a trident hit: run as the
    /// guest that threw it, and not at all once they have left.
    fn thrower_hit(
        &mut self,
        guest: Option<u32>,
        victim: &horizon_client::advancements::EntityView,
        direct: horizon_client::advancements::EntityView,
        damage: f32,
    ) {
        let Some(conn) = guest.filter(|c| self.lan_acting != Some(*c)) else {
            self.player_hit(victim, "minecraft:trident", Some(direct), damage);
            return;
        };
        let Some(mut host) = self.lan.take() else {
            return;
        };
        self.as_guest(&mut host, conn, |g| {
            g.player_hit(victim, "minecraft:trident", Some(direct), damage)
        });
        self.lan = Some(host);
    }
    pub(super) fn tick_tridents(&mut self) {
        let mut i = 0;
        while i < self.tridents.len() {
            let mut t = self.tridents.remove(i);
            let owner_pos = self.trident_owner_pos(t.guest);
            t.previous = t.position;
            if t.in_ground_time > 4 {
                t.dealt_damage = true;
            }
            if t.loyalty > 0 && (t.dealt_damage || t.no_physics) {
                if let Some((_, owner_eye)) = owner_pos {
                    let was_returning = t.no_physics;
                    t.no_physics = true;
                    t.in_ground = false;
                    t.loyalty_pull(owner_eye);
                    if !was_returning {
                        t.needs_sync = true;
                    }
                    if t.returning == 0 {
                        self.trident_sound(
                            "minecraft:item.trident.return",
                            [t.position.x, t.position.y, t.position.z],
                            10.0,
                            1.0,
                        );
                    }
                    t.returning += 1;
                }
            }
            if t.in_ground {
                let probe = Aabb::new(t.position, t.position).inflate(Vec3::new(0.06, 0.06, 0.06));
                let mut scene = SceneCollisions {
                    world: &self.world,
                    binding: self.collision,
                    subject: None,
                };
                // AbstractArrow.shouldFall: unstick when no collider touches it.
                let should_fall = !t.no_physics
                    && self
                        .world
                        .loaded(t.position.x.floor() as i32, t.position.z.floor() as i32)
                    && no_collision_empty(&mut scene, probe);
                if should_fall {
                    t.in_ground = false;
                    t.in_ground_time = 0;
                    t.needs_sync = true;
                } else {
                    t.in_ground_time += 1;
                }
            }
            if t.in_ground {
                // Still stuck in a block.
            } else if t.no_physics {
                t.position = Vec3::new(
                    t.position.x + t.velocity.x,
                    t.position.y + t.velocity.y,
                    t.position.z + t.velocity.z,
                );
            } else {
                // Point raycast first (`AbstractArrow.stepMoveAndHit`), then mobs/crystals up to that point.
                let (from, flight) = (t.position, t.velocity);
                let to = from.add_vector(flight);
                let block_hit = {
                    let mut rays = ColliderRays {
                        scene: SceneCollisions {
                            world: &self.world,
                            binding: self.collision,
                            subject: None,
                        },
                        context: CollisionContext::empty(false),
                    };
                    match clip_world(
                        &mut rays,
                        from,
                        to,
                        RayBlockMode::Collider,
                        RayFluidMode::None,
                        1024,
                    ) {
                        Ok(res) if !res.miss => Some(res.hit),
                        _ => None,
                    }
                };
                let end = block_hit.map_or(to, |hit| hit.location);
                let flight_to_end = Vec3::new(end.x - from.x, end.y - from.y, end.z - from.z);
                let mut hit_mob = None;
                let mut hit_crystal = None;
                if !t.dealt_damage {
                    for m in self.mobs.iter().filter(|m| m.alive()) {
                        if let Some(d) = segment_box(from, flight_to_end, m.bounds())
                            && hit_mob.is_none_or(|(_, best)| d < best)
                        {
                            hit_mob = Some((m.id, d));
                        }
                    }
                    for (idx, c) in self.crystals.iter().enumerate() {
                        let p = c.position;
                        let crystal_box = Aabb::new(
                            Vec3::new(p.x - 1.0, p.y, p.z - 1.0),
                            Vec3::new(p.x + 1.0, p.y + 2.0, p.z + 1.0),
                        );
                        if let Some(d) = segment_box(from, flight_to_end, crystal_box)
                            && hit_crystal.is_none_or(|(_, best)| d < best)
                        {
                            hit_crystal = Some((idx, d));
                        }
                    }
                }
                let mob_hit = hit_mob.filter(|&(_, dm)| hit_crystal.is_none_or(|(_, dc)| dm <= dc));
                let crystal_hit = hit_crystal.filter(|_| mob_hit.is_none());
                if let Some((id, hit_t)) = mob_hit {
                    t.position = Vec3::new(
                        from.x + flight_to_end.x * hit_t,
                        from.y + flight_to_end.y * hit_t,
                        from.z + flight_to_end.z * hit_t,
                    );
                    // ThrownTrident.getDamage: `EnchantmentHelper.modifyDamage` on 8
                    // (impaling hits `#sensitive_to_impaling`, the aquatic tag).
                    let victim = self
                        .mobs
                        .iter()
                        .find(|m| m.id == id)
                        .map(|m| m.kind.id.clone());
                    let ctx = EffectContext {
                        this: victim.as_deref(),
                        attacker: Some("minecraft:player"),
                        direct_attacker: Some("minecraft:trident"),
                        is_direct: true,
                        damage_type: Some("minecraft:trident"),
                        items: Some(self.res.items()),
                        ..Default::default()
                    };
                    let damage = self.res.stations().enchantments.modify_value(
                        Some(&t.stack),
                        "minecraft:damage",
                        &ctx,
                        &mut self.world.random,
                        8.0,
                    );
                    t.dealt_damage = true;
                    t.needs_sync = true;
                    let mut hurt_at = None;
                    if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                        let hit_from = Some([t.position.x, t.position.y, t.position.z]);
                        let hurt = m.damage(
                            damage,
                            Damage {
                                kind: DamageKind::Arrow,
                                attacker: Some(Who::Player),
                                from: hit_from,
                            },
                        );
                        if hurt {
                            hurt_at = Some([m.position.x, m.position.y, m.position.z]);
                        }
                    }
                    // `minecraft:post_attack` of Channeling, on the victim.
                    if let Some(at) = hurt_at
                        && t.stack.enchantment_level("minecraft:channeling") > 0
                    {
                        self.channel_lightning(at);
                    }
                    if hurt_at.is_some()
                        && let Some(m) = self.mobs.iter().find(|m| m.id == id)
                    {
                        // LivingEntity.hurtServer: PLAYER_HURT_ENTITY.
                        let victim = self.mob_entity(m);
                        let direct = horizon_client::advancements::EntityView {
                            kind: "minecraft:trident".into(),
                            position: [t.position.x, t.position.y, t.position.z],
                            ..Default::default()
                        };
                        self.thrower_hit(t.guest, &victim, direct, damage);
                    }
                    self.trident_sound(
                        "minecraft:item.trident.hit",
                        [t.position.x, t.position.y, t.position.z],
                        1.0,
                        1.0,
                    );
                    // ProjectileDeflection.REVERSE scaled by (0.02, 0.2, 0.02).
                    t.velocity = Vec3::new(
                        -t.velocity.x * 0.02,
                        -t.velocity.y * 0.2,
                        -t.velocity.z * 0.02,
                    );
                } else if let Some((crystal_idx, hit_t)) = crystal_hit {
                    t.position = Vec3::new(
                        from.x + flight_to_end.x * hit_t,
                        from.y + flight_to_end.y * hit_t,
                        from.z + flight_to_end.z * hit_t,
                    );
                    t.dealt_damage = true;
                    t.needs_sync = true;
                    // EndCrystal ids start at SPECIAL + 16 (game/dragon.rs).
                    let special_id = super::dragon::SPECIAL + 16 + crystal_idx as u32;
                    if let Some(conn) = t.guest.filter(|c| self.lan_acting != Some(*c)) {
                        if let Some(mut host) = self.lan.take() {
                            self.as_guest(&mut host, conn, |g| {
                                g.hit_special(special_id, 0.0, true, true);
                            });
                            self.lan = Some(host);
                        } else {
                            self.hit_special(special_id, 0.0, true, true);
                        }
                    } else {
                        self.hit_special(special_id, 0.0, true, true);
                    }
                    self.trident_sound(
                        "minecraft:item.trident.hit",
                        [t.position.x, t.position.y, t.position.z],
                        1.0,
                        1.0,
                    );
                    // ProjectileDeflection.REVERSE scaled by (0.02, 0.2, 0.02).
                    t.velocity = Vec3::new(
                        -t.velocity.x * 0.02,
                        -t.velocity.y * 0.2,
                        -t.velocity.z * 0.02,
                    );
                } else if let Some(hit) = block_hit {
                    t.position = hit.location;
                    if t.stack.enchantment_level("minecraft:channeling") > 0 {
                        self.channel_rod_hit(from, flight);
                    }
                    t.in_ground = true;
                    t.velocity = Vec3::ZERO;
                    t.needs_sync = true;
                    self.trident_sound(
                        "minecraft:item.trident.hit_ground",
                        [t.position.x, t.position.y, t.position.z],
                        1.0,
                        1.0,
                    );
                } else {
                    t.position = to;
                }
                if !t.in_ground {
                    // A trident's water inertia (0.99) equals the air drag; gravity 0.05.
                    let drag = 0.99;
                    t.velocity = Vec3::new(
                        t.velocity.x * drag,
                        t.velocity.y * drag - 0.05,
                        t.velocity.z * drag,
                    );
                    let h = (t.velocity.x * t.velocity.x + t.velocity.z * t.velocity.z).sqrt();
                    t.yaw = t.velocity.x.atan2(t.velocity.z).to_degrees() as f32;
                    t.pitch = t.velocity.y.atan2(h).to_degrees() as f32;
                }
            }
            // playerTouch: stuck or returning tridents go back to their thrower (host or guest).
            if (t.in_ground || t.no_physics)
                && let Some((feet, _)) = owner_pos
            {
                let near = (t.position.x - feet.x).abs() < 1.0
                    && (t.position.z - feet.z).abs() < 1.0
                    && t.position.y > feet.y - 1.0
                    && t.position.y < feet.y + 2.5;
                if near {
                    let pitch = ((self.world.random.next_float()
                        - self.world.random.next_float())
                        * 0.7
                        + 1.0)
                        * 2.0;
                    let at = [feet.x, feet.y, feet.z];
                    if let Some(conn) = t.guest {
                        let mut picked = t.creative_only;
                        if let Some(mut host) = self.lan.take() {
                            let guest_entity_id = host
                                .hub
                                .guests
                                .iter()
                                .find(|g| g.conn == conn)
                                .map(|g| g.entity_id);
                            if !t.creative_only {
                                let stack = t.stack.clone();
                                picked = self
                                    .as_guest(&mut host, conn, |g| g.give(stack).is_none())
                                    .unwrap_or(false);
                            }
                            if picked && let Some(eid) = guest_entity_id {
                                if t.id != 0 {
                                    host.hub.take_item(t.id as i32, eid, 1, at);
                                }
                                host.hub.sound(
                                    "minecraft:entity.item.pickup",
                                    at,
                                    0.2,
                                    pitch,
                                    7,
                                    None,
                                );
                            }
                            self.lan = Some(host);
                        }
                        if picked {
                            self.audio.play(
                                "minecraft:entity.item.pickup",
                                Some(at),
                                0.2,
                                pitch,
                            );
                            continue;
                        }
                    } else {
                        if !t.creative_only {
                            let stack = t.stack.clone();
                            if let Some(rest) = self.give(stack) {
                                self.spawn_item(rest, at, [0.0; 3], 0);
                            }
                        }
                        self.audio
                            .play("minecraft:entity.item.pickup", Some(at), 0.2, pitch);
                        continue;
                    }
                }
            }
            self.tridents.insert(i, t);
            i += 1;
        }
    }
    /// ThrownTridentRenderer.
    pub(super) fn trident_geometry(&self, camera: glam::DVec3, alpha: f64, out: &mut Vec<Vertex>) {
        let Some(model) = &self.trident_model else {
            return;
        };
        let Some(uv) = self
            .gui
            .atlas
            .sprites
            .get("entity/trident/trident")
            .map(|r| [r.u0, r.v0, r.u1, r.v1])
        else {
            return;
        };
        // AbstractArrow.shouldRenderAtSqrDistance: ten times the default.
        let range = 10.0
            * super::entity_culling::default_range(
                glam::DVec3::splat(2.0 * HALF),
                self.view_scale(),
            );
        for t in &self.tridents {
            // EntityRenderer.shouldRender; ThrownTridentRenderer grows the box by 1.5.
            if !self.standing_entity_in_view(
                camera,
                super::entity_culling::at(t.previous),
                super::entity_culling::at(t.position),
                alpha,
                2.0 * HALF,
                2.0 * HALF,
                range,
                1.5,
            ) {
                continue;
            }
            let p = glam::DVec3::new(
                t.previous.x + (t.position.x - t.previous.x) * alpha,
                t.previous.y + (t.position.y - t.previous.y) * alpha,
                t.previous.z + (t.position.z - t.previous.z) * alpha,
            ) - camera;
            let base = glam::Mat4::from_translation(p.as_vec3())
                * glam::Mat4::from_rotation_y((t.yaw - 90.0).to_radians())
                * glam::Mat4::from_rotation_z((t.pitch + 90.0).to_radians());
            let l = self.world.light(
                t.position.x.floor() as i32,
                t.position.y.floor() as i32,
                t.position.z.floor() as i32,
            );
            let packed = (u32::from(l >> 4) * 16) | ((u32::from(l & 15) * 16) << 8);
            let poses = Poses::new(model);
            horizon_client::mobs::render::draw(
                model,
                base,
                &poses,
                uv,
                0xFFFF_FFFF,
                packed,
                0,
                out,
            );
        }
    }
}

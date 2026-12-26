use avian3d::{
    math::{ToF32Precision as _, ToRealPrecision as _},
    prelude::*,
};
use bevy::{
    camera::visibility::RenderLayers, color::palettes::tailwind, light::NotShadowCaster, prelude::*,
};
use bevy_enhanced_input::prelude::*;
use std::collections::HashSet;
use std::f32::consts::FRAC_PI_2;

//use bevy::camera_controller::free_camera::FreeCamera;

#[derive(Component, Default, Clone)]
struct CharacterController {
    velocity: Vec3,
}

#[derive(Debug, Component, Deref, DerefMut, Clone)]
struct CameraSensitivity(Vec2);

/// Stores the YXZ controls for a given Camera
#[derive(Debug, Component, Default, Clone)]
struct CameraControls {
    yaw: f32,
    pitch: f32,
    roll: f32,
}

impl Default for CameraSensitivity {
    fn default() -> Self {
        Self(Vec2::new(0.003, 0.002))
    }
}

#[derive(Debug, Component, Default, Clone)]
struct WorldModelCamera;

/// Used implicitly by all entities without a `RenderLayers` component.
/// Our world model camera and all objects other than the player are on this layer.
/// The light source belongs to both layers.
pub const DEFAULT_RENDER_LAYER: usize = 0;

/// Used by the view model camera and the player's arm.
/// The light source belongs to both layers.
pub const VIEW_MODEL_RENDER_LAYER: usize = 1;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_input_context::<CharacterController>();
        app.add_systems(Startup, init_camera_controls);
        app.add_systems(
            FixedUpdate,
            (
                apply_gravity,
                apply_movement_damping,
                move_player,
                perform_move_and_slide,
            )
                .chain(),
        );
        app.add_observer(rotate_player_cameras);
    }
}

#[derive(InputAction)]
#[action_output(Vec3)]
struct Move;

#[derive(InputAction)]
#[action_output(Vec2)]
struct Rotate;

pub fn player_init() -> impl Scene {
    const PLAYER_SHAPE: Capsule3d = Capsule3d::new(0.5, 1.0);
    bsn! {
        #PC
        Mesh3d(asset_value(PLAYER_SHAPE))
        RigidBody::Kinematic
        Collider::from(PLAYER_SHAPE)
        Transform::from_xyz(0.0, 0.5, 0.0)
        MaxLinearSpeed(15.)
        Visibility
        Children[
            Camera3d
            Camera{is_active: true}
            Projection::from(PerspectiveProjection {
                fov: 90.0_f32.to_radians(),
                ..default()
            })
            RenderLayers::layer(DEFAULT_RENDER_LAYER)
            CameraSensitivity
            CameraControls
            WorldModelCamera
            --
            Camera3d
            Camera {
                order: 1,
                ..default::<Camera>()
            }
            Projection::from(PerspectiveProjection {
                fov: 70.0_f32.to_radians(),
                ..default()
            })
            RenderLayers::layer(VIEW_MODEL_RENDER_LAYER)
            CameraSensitivity
            CameraControls
            Children[
                Mesh3d(asset_value(Cuboid::new(0.1, 0.1, 0.5)))
                MeshMaterial3d::<StandardMaterial>(asset_value(Color::from(tailwind::TEAL_200)))
                Transform::from_xyz(0.2, -0.1, -0.25)
                RenderLayers::layer(VIEW_MODEL_RENDER_LAYER)
                NotShadowCaster
            ]
        ]
        CharacterController
        Actions<CharacterController> [
            Action<Move>::new()
            ~SwizzleAxis::XZY
            Bindings[
                {preset::cardinal::wasd_keys()}
            ]
            --
            Action<Rotate>::new()
            ~Negate::all()
            Bindings[
                Binding::mouse_motion()
            ]
        ]
    }
}

/// Initializes the camera controls based on the Camera rotation at startup.
///
/// This prevents issues within Avian with NaN or infinite values, as the Default
/// trait initializes every struct value to 0.0
fn init_camera_controls(
    mut cameras: Query<(&Transform, &mut CameraControls, &ChildOf), With<Camera>>,
) {
    for (ct, mut cc, _cp) in &mut cameras {
        (cc.yaw, cc.pitch, cc.roll) = ct.rotation.to_euler(EulerRot::YXZ);
    }
}

fn rotate_player_cameras(
    moving: On<Fire<Rotate>>,
    // We can get the cameras by querying for entities that have a ChildOf
    // i.e. Camera Entities that are a child of some other entity
    mut cameras: Query<
        (
            &mut Transform,
            &CameraSensitivity,
            &mut CameraControls,
            &ChildOf,
        ),
        With<Camera>,
    >,
) {
    for (mut ct, cs, mut cc, _cp) in &mut cameras {
        let delta_yaw = cs.x * moving.value.x;
        let delta_pitch = cs.y * moving.value.y;

        (cc.yaw, cc.pitch, cc.roll) = ct.rotation.to_euler(EulerRot::YXZ);
        cc.yaw += delta_yaw;

        const PITCH_LIMIT: f32 = FRAC_PI_2 - 0.01;
        cc.pitch = (cc.pitch + delta_pitch).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        //dbg!(&ct);
        // We can rotate the camera from this query
        ct.rotation = Quat::from_euler(EulerRot::YXZ, cc.yaw, cc.pitch, cc.roll);
    }
}

/// Updates player velocity based on movement
fn move_player(
    // BUG: When unpressed, the poll action results in NaN values, preventing the movement calculations from running
    move_action: Single<&Action<Move>>,
    player: Single<&mut CharacterController>,
    camera: Single<
        (&GlobalTransform, &CameraControls, &ChildOf),
        (With<Camera>, Without<WorldModelCamera>),
    >,
    time: Res<Time>,
) {
    /// The limiting value of the velocity calculation.
    const SPEED_SCALE: f32 = 10.;
    let delta_secs = time.delta_secs();
    let moving = move_action.into_inner();

    let (cgt, cc, _cp) = camera.into_inner();
    let forward_basis = cgt.forward();
    let strafe_basis = cgt.right();

    let mut controller = player.into_inner();
    let cam_basis = Transform::from_rotation(Quat::from_rotation_y(cc.yaw));

    let fcalc = moving.z * forward_basis.project_onto(cam_basis.forward().as_vec3());
    let scalc = moving.x * strafe_basis.project_onto(cam_basis.right().as_vec3());

    controller.velocity.z = ((fcalc + scalc) * delta_secs).normalize().z * SPEED_SCALE;
    controller.velocity.x = ((fcalc + scalc) * delta_secs).normalize().x * SPEED_SCALE;
    dbg!(controller.velocity);
}

fn perform_move_and_slide(
    player: Single<(Entity, &Collider, &mut CharacterController, &mut Transform)>,
    move_and_slide: MoveAndSlide,
    time: Res<Time>,
) {
    let (entity, collider, mut controller, mut transform) = player.into_inner();
    let velocity = controller.velocity;
    let filter = SpatialQueryFilter::from_excluded_entities([entity]);
    let mut collisions = HashSet::new();
    let out = move_and_slide.move_and_slide(
        collider,
        transform.translation.real(),
        transform.rotation,
        velocity,
        time.delta(),
        &MoveAndSlideConfig::default(),
        &filter,
        |hit| {
            collisions.insert(hit.entity);
            MoveAndSlideHitResponse::Accept
        },
    );
    transform.translation = out.position.f32();
    controller.velocity = out.projected_velocity;
    //info!("Colliding with entities: {:?}", collisions);
}

fn apply_gravity(time: Res<Time>, player: Single<&mut CharacterController>) {
    const GRAVITY: Vec3 = Vec3::new(0.0, -9.81 * 2.0, 0.0);
    const TERMINAL_VELOCITY: f32 = 50.0;
    let delta_secs = time.delta_secs();
    let mut controller = player.into_inner();

    let gravity_direction = GRAVITY.normalize_or_zero();

    let velocity_along_gravity = controller.velocity.dot(gravity_direction);
    if velocity_along_gravity < TERMINAL_VELOCITY {
        let new_velocity = controller.velocity + GRAVITY * delta_secs;

        let new_velocity_along_gravity = new_velocity.dot(gravity_direction);
        if new_velocity_along_gravity < TERMINAL_VELOCITY {
            controller.velocity = new_velocity;
        } else {
            controller.velocity = gravity_direction * TERMINAL_VELOCITY
        }
    }
}

fn apply_movement_damping(time: Res<Time>, player: Single<&mut CharacterController>) {
    let delta_secs = time.delta_secs();
    const DAMPING: f32 = 10.0;

    let mut controller = player.into_inner();
    controller.velocity.x *= 1.0 / (1.0 + delta_secs * DAMPING);
    controller.velocity.z *= 1.0 / (1.0 + delta_secs * DAMPING);
}

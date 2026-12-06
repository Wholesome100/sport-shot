use std::f32::consts::FRAC_PI_2;

use avian3d::prelude::*;
use bevy::{
    camera::visibility::RenderLayers, color::palettes::tailwind,
    input::mouse::AccumulatedMouseMotion, light::NotShadowCaster, prelude::*,
};

use bevy_enhanced_input::prelude::*;

//use bevy::camera_controller::free_camera::FreeCamera;

#[derive(Component, Default, Clone)]
struct PlayerChar;

#[derive(Debug, Component, Deref, DerefMut, Clone)]
struct CameraSensitivity(Vec2);

#[derive(Component, Debug, Clone, Default)]
struct PlayerCamera;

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
        app.add_input_context::<PlayerChar>();
        app.add_observer(player_move);
        app.add_observer(player_rotate);
        app.add_systems(Update, move_player_camera);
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
        RigidBody::Dynamic
        Collider::from(PLAYER_SHAPE)
        LockedAxes::ROTATION_LOCKED
        Transform::from_xyz(0.0, 0.5, 0.0)
        Friction::ZERO.with_combine_rule(CoefficientCombine::Min)
        Restitution::ZERO.with_combine_rule(CoefficientCombine::Min)
        GravityScale(2.0)
        LinearDamping(6.7)
        CameraSensitivity
        Visibility
        Children[
            Camera{is_active: true}
            PlayerCamera
            WorldModelCamera
            Camera3d
            Projection::from(PerspectiveProjection {
                fov: 90.0_f32.to_radians(),
                ..default()
            })
            RenderLayers::layer(DEFAULT_RENDER_LAYER)
            --
            Camera3d
            PlayerCamera
            Camera {
                order: 1,
                ..default::<Camera>()
            }
            Projection::from(PerspectiveProjection {
                fov: 70.0_f32.to_radians(),
                ..default()
            })
            RenderLayers::layer(VIEW_MODEL_RENDER_LAYER)
            Children[
                Mesh3d(asset_value(Cuboid::new(0.1, 0.1, 0.5)))
                MeshMaterial3d::<StandardMaterial>(asset_value(Color::from(tailwind::TEAL_200)))
                Transform::from_xyz(0.2, -0.1, -0.25)
                RenderLayers::layer(VIEW_MODEL_RENDER_LAYER)
                NotShadowCaster
            ]
        ]
        PlayerChar
        Actions<PlayerChar> [
            Action<Move>::new()
            ~Scale::splat(30.0)
            ~SwizzleAxis::XZY
            Bindings[
                {preset::cardinal::wasd_keys()}
            ]
            --
            Action<Rotate>::new()
            ~Negate::x()
            Bindings[
                Binding::mouse_motion()
            ]
        ]
    }
}

fn player_rotate(
    moving: On<Fire<Rotate>>,
    // We can get the cameras by querying for entities that have a ChildOf
    // i.e. Camera Entities that are a child of some other entity
    mut cameras: Query<(&mut Transform, &ChildOf), With<Camera>>,
    // We can also pull Children component off the PlayerChar, and iterate through that
    mut parent: Single<&Children, With<PlayerChar>>,
    // NOTE: Queries can be used later but if they try to get something already queried like a transform, that is a panic!
    // The query below will cause a panic becuase we already queried for transforms in the camera!
    //trans_query: Query<&Transform>,
    time: Res<Time>,
) {
    // Experimenting with pulling from Children list
    // let child_list = parent.into_inner();
    // dbg!(child_list);
    // for child in child_list {
    //     let child_transform = trans_query.get(child.entity());
    //     dbg!(child_transform);
    // }

    let delta_secs = time.delta_secs();
    for (mut ct, cp) in &mut cameras {
        dbg!(&ct);
        // We can rotate the camera from this query
        ct.rotate_y(delta_secs * moving.value[0]);
    }
}

fn player_move(
    moving: On<Fire<Move>>,
    mut players: Query<&mut LinearVelocity, With<PlayerChar>>,
    time: Res<Time>,
) {
    let delta_secs = time.delta_secs();
    let &cuber = players.get(moving.context).unwrap();

    for mut linear_velocity in &mut players {
        // Because this is a kinematic body with no friction to stop it
        // Once the velocity is greater than the moving value it flies off
        // This works, the issue now is stopping it from flying off
        // The issue was that I was using the positional data in velocity, so the further cuber went, the faster
        // linear_velocity.x += delta_secs * moving.value.x;
        // dbg!(&linear_velocity, cuber.x, delta_secs, moving.value.x);
        // linear_velocity.z -= delta_secs * moving.value.z;
        //
        linear_velocity.0 += delta_secs * moving.value.cross(Vec3::splat(-20.0));
    }
    //
    // let mut cuber = players.get_mut(moving.context).unwrap();
    // cuber.translation = cuber.translation + moving.value;
}

fn move_player_camera(
    accumulated_mouse_motion: Res<AccumulatedMouseMotion>,
    player: Single<(&mut Transform, &CameraSensitivity), With<PlayerCamera>>,
) {
    let (mut transform, camera_sensitivity) = player.into_inner();

    let delta = accumulated_mouse_motion.delta;

    if delta != Vec2::ZERO {
        let delta_yaw = -delta.x * camera_sensitivity.x;
        let delta_pitch = -delta.y * camera_sensitivity.y;

        let (yaw, pitch, roll) = transform.rotation.to_euler(EulerRot::YXZ);
        let yaw = yaw + delta_yaw;

        const PITCH_LIMIT: f32 = FRAC_PI_2 - 0.01;
        let pitch = (pitch + delta_pitch).clamp(-PITCH_LIMIT, PITCH_LIMIT);

        transform.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
    }
}

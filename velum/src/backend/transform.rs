//! Transformations locales des objets 2D et 3D.
//!
//! Les angles sont exprimés en radians.
//! Les points reçoivent la translation, les vecteurs uniquement
//! la partie linéaire de la transformation.

pub use d2::Transform2d;
pub use d3::Transform3d;

pub mod d2
{
    use glam::{Affine2, Mat2, Mat4, Vec2, Vec4};

    /// Transformation locale dans un repère où X va vers la droite

    /// et Y vers le bas. Une rotation positive est horaire à l'écran.

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Transform2d
    {
        pub translation: Vec2,
        pub rotation:    f32,
        pub scale:       Vec2,
    }

    pub const IDENTITY: Transform2d = Transform2d
    {
        translation: Vec2::ZERO,
        rotation:    0.0,
        scale:       Vec2::ONE,
    };

    impl Default for Transform2d
    {
        fn default() -> Self
        {
            IDENTITY
        }
    }

    pub fn new(translation: Vec2, rotation: f32, scale: Vec2) -> Transform2d
    {
        Transform2d
        {
            translation,
            rotation,
            scale,
        }
    }

    pub fn from_translation(translation: Vec2) -> Transform2d
    {
        Transform2d
        {
            translation,
            ..IDENTITY
        }
    }

    /// Déplace l'objet dans le repère du parent.

    pub fn translate(transform: &mut Transform2d, delta: Vec2)
    {
        transform.translation += delta;
    }

    /// Suit les axes de l'objet, indépendamment de son échelle.

    pub fn translate_local(transform: &mut Transform2d, delta: Vec2)
    {
        transform.translation += Mat2::from_angle(transform.rotation) * delta;
    }

    pub fn rotate(transform: &mut Transform2d, angle: f32)
    {
        transform.rotation += angle;
    }

    /// Multiplie l'échelle actuelle, axe par axe.

    pub fn scale_by(transform: &mut Transform2d, factor: Vec2)
    {
        transform.scale *= factor;
    }

    /// Place un point local à la position voulue dans le repère du parent.

    pub fn place_anchor(transform: &mut Transform2d, anchor: Vec2, position: Vec2)
    {
        transform.translation = position - transform_vector(transform, anchor);
    }

    /// Tourne autour d'un pivot exprimé dans le repère du parent.

    pub fn rotate_around(transform: &mut Transform2d, pivot: Vec2, angle: f32)
    {
        let offset = transform.translation - pivot;
        transform.translation = pivot + Mat2::from_angle(angle) * offset;
        rotate(transform, angle);
    }

    pub fn transform_vector(transform: &Transform2d, vector: Vec2) -> Vec2
    {
        Mat2::from_angle(transform.rotation) * (vector * transform.scale)
    }

    pub fn transform_point(transform: &Transform2d, point: Vec2) -> Vec2
    {
        transform.translation + transform_vector(transform, point)
    }

    pub fn to_affine(transform: &Transform2d) -> Affine2
    {
        Affine2::from_scale_angle_translation(
            transform.scale,
            transform.rotation,
            transform.translation,
        )
    }

    /// Matrice homogène 4 × 4 pour un shader qui travaille sur le plan XY.

    pub fn to_mat4(transform: &Transform2d) -> Mat4
    {
        let affine = to_affine(transform);

        Mat4::from_cols(
            affine.matrix2.x_axis.extend(0.0).extend(0.0),
            affine.matrix2.y_axis.extend(0.0).extend(0.0),
            Vec4::Z,
            affine.translation.extend(0.0).extend(1.0),
        )
    }

    /// Compose une transformation locale avec celle du parent dans le monde.

    pub fn compose(parent: Affine2, local: &Transform2d) -> Affine2
    {
        parent * to_affine(local)
    }

    /// Accepte aussi le résultat d'une composition parent-enfant.

    pub fn try_inverse(transform: &Affine2) -> Option<Affine2>
    {
        let determinant = transform.matrix2.determinant();
        if determinant == 0.0
            || !determinant.is_finite()
        {
            return None;
        }

        let inverse = transform.inverse();
        inverse.is_finite().then_some(inverse)
    }
}

pub mod d3
{
    use glam::{Affine3A, Mat3, Mat4, Quat, Vec3};

    /// Repère droit, Y vers le haut et -Z vers l'avant.

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Transform3d
    {
        pub translation: Vec3,
        rotation:        Quat,
        pub scale:       Vec3,
    }

    pub const IDENTITY: Transform3d = Transform3d
    {
        translation: Vec3::ZERO,
        rotation:    Quat::IDENTITY,
        scale:       Vec3::ONE,
    };

    impl Default for Transform3d
    {
        fn default() -> Self
        {
            IDENTITY
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum RotationError
    {
        InvalidQuaternion,
        InvalidDirection,
        InvalidUp,
        ParallelUp,
    }

    /// Accepte un quaternion non unitaire si sa norme est exploitable.

    fn normalize_rotation(rotation: Quat) -> Result<Quat, RotationError>
    {
        let length = rotation.length();
        if length == 0.0
            || !length.is_finite()
        {
            return Err(RotationError::InvalidQuaternion);
        }

        let normalized = rotation / length;
        if !normalized.is_finite()
        {
            return Err(RotationError::InvalidQuaternion);
        }

        Ok(normalized)
    }

    pub fn new(translation: Vec3, rotation: Quat, scale: Vec3,) -> Result<Transform3d, RotationError>
    {
        Ok(Transform3d
            {
                translation,
                rotation: normalize_rotation(rotation)?,
                scale,
            })
    }

    pub fn from_translation(translation: Vec3) -> Transform3d
    {
        Transform3d
        {
            translation,
            ..IDENTITY
        }
    }

    pub fn rotation(transform: &Transform3d) -> Quat
    {
        transform.rotation
    }

    pub fn set_rotation(transform: &mut Transform3d, rotation: Quat,) -> Result<(), RotationError>
    {
        transform.rotation = normalize_rotation(rotation)?;
        Ok(())
    }

    pub fn translate(transform: &mut Transform3d, delta: Vec3)
    {
        transform.translation += delta;
    }

    /// Suit les axes de l'objet, indépendamment de son échelle.

    pub fn translate_local(transform: &mut Transform3d, delta: Vec3)
    {
        transform.translation += transform.rotation * delta;
    }

    pub fn scale_by(transform: &mut Transform3d, factor: Vec3)
    {
        transform.scale *= factor;
    }

    /// Applique la rotation autour des axes de l'objet.

    pub fn rotate_local(transform: &mut Transform3d, delta: Quat,) -> Result<(), RotationError>
    {
        let delta = normalize_rotation(delta)?;
        set_rotation(transform, transform.rotation * delta)
    }

    /// Applique la rotation autour des axes du parent.

    pub fn rotate_parent(transform: &mut Transform3d, delta: Quat,) -> Result<(), RotationError>
    {
        let delta = normalize_rotation(delta)?;
        set_rotation(transform, delta * transform.rotation)
    }

    /// Tourne la position et l'orientation autour d'un pivot du parent.

    pub fn rotate_around(transform: &mut Transform3d, pivot: Vec3, delta: Quat,) -> Result<(), RotationError>
    {
        let delta  = normalize_rotation(delta)?;
        let offset = transform.translation - pivot;

        set_rotation(transform, delta * transform.rotation)?;
        transform.translation = pivot + delta * offset;
        Ok(())
    }

    pub fn forward(transform: &Transform3d) -> Vec3
    {
        transform.rotation * Vec3::NEG_Z
    }

    pub fn right(transform: &Transform3d) -> Vec3
    {
        transform.rotation * Vec3::X
    }

    pub fn up(transform: &Transform3d) -> Vec3
    {
        transform.rotation * Vec3::Y
    }

    /// Oriente l'axe local -Z vers une cible dans le repère du parent.

    /// En cas d'erreur, l'orientation précédente est conservée.

    pub fn look_at(transform: &mut Transform3d, target: Vec3, up_hint: Vec3,) -> Result<(), RotationError>
    {
        let forward = (target - transform.translation)
            .try_normalize()
            .ok_or(RotationError::InvalidDirection)?;

        let up_hint = up_hint
            .try_normalize()
            .ok_or(RotationError::InvalidUp)?;

        let right = forward.cross(up_hint);
        if right.length_squared() <= f32::EPSILON
        {
            return Err(RotationError::ParallelUp);
        }

        let right = right.normalize();
        let up    = right.cross(forward);
        let basis = Mat3::from_cols(right, up, -forward);

        set_rotation(transform, Quat::from_mat3(&basis))
    }

    pub fn transform_vector(transform: &Transform3d, vector: Vec3) -> Vec3
    {
        transform.rotation * (vector * transform.scale)
    }

    pub fn transform_point(transform: &Transform3d, point: Vec3) -> Vec3
    {
        transform.translation + transform_vector(transform, point)
    }

    pub fn place_anchor(transform: &mut Transform3d, anchor: Vec3, position: Vec3)
    {
        transform.translation = position - transform_vector(transform, anchor);
    }

    pub fn to_affine(transform: &Transform3d) -> Affine3A
    {
        Affine3A::from_scale_rotation_translation(
            transform.scale,
            transform.rotation,
            transform.translation,
        )
    }

    pub fn to_mat4(transform: &Transform3d) -> Mat4
    {
        Mat4::from_scale_rotation_translation(
            transform.scale,
            transform.rotation,
            transform.translation,
        )
    }

    pub fn compose(parent: Affine3A, local: &Transform3d) -> Affine3A
    {
        parent * to_affine(local)
    }

    pub fn try_inverse(transform: &Affine3A) -> Option<Affine3A>
    {
        let determinant = transform.matrix3.determinant();
        if determinant == 0.0
            || !determinant.is_finite()
        {
            return None;
        }

        let inverse = transform.inverse();
        inverse.is_finite().then_some(inverse)
    }

    /// Inverse transposée de la partie linéaire de la matrice modèle.

    /// Le shader doit renormaliser la normale après multiplication.

    pub fn normal_matrix(model: &Affine3A) -> Option<Mat3>
    {
        let linear      = Mat3::from(model.matrix3);
        let determinant = linear.determinant();
        if determinant == 0.0
            || !determinant.is_finite()
        {
            return None;
        }

        let normal = linear.inverse().transpose();
        normal.is_finite().then_some(normal)
    }
}

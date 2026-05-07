pub use godot::global::{godot_error, godot_print, godot_warn};

/// Debugging Trait used alongside dungeon_print!(), dungeon_warn!() and dungeon_err!() macros.
pub trait DungeonDebug {
    fn get_debug_print(&self) -> bool;
    fn get_debug_warning(&self) -> bool;
    fn get_debug_error(&self) -> bool {
        true
    }
}

/// Macro that implements DungeonDebug trait automatically. insists on the existence of
/// debug_print:bool and debug_warning: bool fields in Self!
#[macro_export]
macro_rules! impl_dungeon_debug {
    ($t:ty) => {
        impl $crate::utils::debug::DungeonDebug for $t {
            #[inline]
            fn get_debug_print(&self) -> bool {
                self.debug_print
            }

            #[inline]
            fn get_debug_warning(&self) -> bool {
                self.debug_warning
            }
        }
    };
}

/// Macro that implements DungeonDebug trait automatically. insists on the existence of
/// "debug_print:bool" and "debug_warning: bool" fields in Self. Therefore the macro can opnly be
/// called in the same module where the Type is defined.
/// eg.:
/// impl_dungeon_debug!(
///    <O, G>
///    Type<O, G>
///    where
///        O: OtherType,
///        G: ?Sized + GenericType<D>,
/// );
#[macro_export]
macro_rules! impl_generic_dungeon_debug {
        (
            <$($generics:tt), *>
            $type:ty
            $(where $($where:tt)+)?
        ) => {
            impl<$($generics), *> $crate::utils::debug::DungeonDebug for $type
               $(where  $($where)+)?
            {
                #[inline]
                fn get_debug_print(&self) -> bool {
                       self.debug_print
                }

                #[inline]
                fn get_debug_warning(&self) -> bool {
                       self.debug_warning
                }
            }
        };
    }

#[macro_export]
macro_rules! dungeon_print {
        ($this:expr, $($arg:tt)*) => {{
            if $this.get_debug_print() {
                $crate::utils::debug::godot_print!($($arg)*);
            }
        }};
    }

#[macro_export]
macro_rules! dungeon_warn {
        ($this:expr, $($arg:tt)*) => {{
            if $this.get_debug_warning() {
                $crate::utils::debug::godot_warn!($($arg)*);
            }
        }};
    }

#[macro_export]
macro_rules! dungeon_err {
        ($this:expr, $($arg:tt)*) => {{
            if $this.get_debug_error() {
                $crate::utils::debug::godot_error!($($arg)*);
            }
        }};
    }

pub use crate::{
    dungeon_err, dungeon_print, dungeon_warn, impl_dungeon_debug, impl_generic_dungeon_debug,
};

//! Configurable diagnostic output through Godot's logging facilities.
//!
//! [`DungeonDebug`](crate::utils::debug::DungeonDebug) provides flags
//! controlling progress messages, warnings, errors, and verbose
//! diagnostics.
//!
//! [`impl_dungeon_debug!`](crate::impl_dungeon_debug!) and
//! [`impl_generic_dungeon_debug!`](crate::impl_generic_dungeon_debug!)
//! implement the trait using boolean fields on a type. The logging
//! macros check the corresponding flag before forwarding a message to Godot.
//!
//! Import [`DungeonDebug`](crate::utils::debug::DungeonDebug) where the
//! logging macros are called so that their trait method calls can be
//! resolved. Logging requires an initialized Godot engine.

pub use godot::global::{godot_error, godot_print, godot_warn};

/// Controls which diagnostic messages an object emits.
///
/// Logging macros query these methods before forwarding messages to Godot.
/// Implementations may read configuration fields or determine the flags
/// dynamically.
///
/// Errors are enabled by default. Verbose diagnostics are disabled by default.
pub trait DungeonDebug {
    /// Returns whether progress and informational messages should be printed.
    fn get_debug_print(&self) -> bool;

    /// Returns whether warning messages should be emitted.
    fn get_debug_warning(&self) -> bool;

    /// Returns whether error messages should be emitted.
    ///
    /// The default implementation returns `true`.
    fn get_debug_error(&self) -> bool {
        true
    }

    /// Returns whether callers should emit additional diagnostic details.
    ///
    /// The default implementation returns `false`.
    fn get_debug_verbose(&self) -> bool {
        false
    }
}

/// Implements [`DungeonDebug`] using a type's boolean configuration fields.
///
/// The type must provide these fields:
///
/// - `debug_print`: enables progress and informational messages.
/// - `debug_warning`: enables warnings.
/// - `debug_verbose`: enables additional diagnostic details.
///
/// The generated implementation reads these fields directly. Invoke the
/// macro where the fields are accessible, normally in the module defining
/// the type.
///
/// Error logging retains the trait's default of `true`. No `debug_error`
/// field is required.
///
/// For generic types, use [`impl_generic_dungeon_debug!`].
///
/// # Examples
///
/// ```
/// use metazelda_rs::utils::debug::{DungeonDebug, impl_dungeon_debug};
///
/// struct Diagnostics {
///     debug_print: bool,
///     debug_warning: bool,
///     debug_verbose: bool,
/// }
///
/// impl_dungeon_debug!(Diagnostics);
///
/// let diagnostics = Diagnostics {
///     debug_print: true,
///     debug_warning: false,
///     debug_verbose: false,
/// };
///
/// assert!(diagnostics.get_debug_print());
/// assert!(!diagnostics.get_debug_warning());
/// assert!(!diagnostics.get_debug_verbose());
/// assert!(diagnostics.get_debug_error());
/// ```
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

            #[inline]
            fn get_debug_verbose(&self) -> bool {
                self.debug_verbose
            }
        }
    };
}

/// Implements [`DungeonDebug`] for a generic type using boolean configuration fields.
///
/// The type must provide `debug_print`, `debug_warning`, and `debug_verbose`
/// fields accessible at the invocation site. Error logging retains the
/// trait's default of `true`.
///
/// Supply the generic parameter names, the implementing type, and an optional
/// `where` clause. Place bounds only in the `where` clause rather than in the
/// generic parameter list.
///
/// # Examples
///
/// ```
/// use metazelda_rs::utils::debug::{
///     DungeonDebug, impl_generic_dungeon_debug,
/// };
///
/// struct Diagnostics<T> {
///     value: T,
///     debug_print: bool,
///     debug_warning: bool,
///     debug_verbose: bool,
/// }
///
/// impl_generic_dungeon_debug!(
///     <T>
///     Diagnostics<T>
///     where
///         T: Clone,
/// );
///
/// let diagnostics = Diagnostics {
///     value: 42,
///     debug_print: false,
///     debug_warning: true,
///     debug_verbose: false,
/// };
///
/// assert!(!diagnostics.get_debug_print());
/// assert!(diagnostics.get_debug_warning());
/// assert!(diagnostics.get_debug_error());
/// ```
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

                #[inline]
                fn get_debug_verbose(&self) -> bool {
                    self.debug_verbose
                }
            }
        };
    }

/// Prints a message to Godot when informational output is enabled.
///
/// The first argument is an expression providing
/// [`DungeonDebug::get_debug_print`]. Remaining arguments are forwarded
/// to Godot's `godot_print!` macro.
///
/// Formatting arguments are evaluated only when output is enabled.
/// Import [`DungeonDebug`] at the invocation site when using its trait method.
///
/// # Examples
///
/// ```no_run
/// use metazelda_rs::utils::debug::{DungeonDebug, dungeon_print};
///
/// struct Diagnostics;
///
/// impl DungeonDebug for Diagnostics {
///     fn get_debug_print(&self) -> bool { true }
///     fn get_debug_warning(&self) -> bool { false }
/// }
///
/// let diagnostics = Diagnostics;
///
/// // Call after Godot has initialized the extension.
/// dungeon_print!(&diagnostics, "Generated {} rooms", 30);
/// ```
#[macro_export]
macro_rules! dungeon_print {
        ($this:expr, $($arg:tt)*) => {{
            if $this.get_debug_print() {
                $crate::utils::debug::godot_print!($($arg)*);
            }
        }};
    }

/// Emits a Godot warning when warning output is enabled.
///
/// The first argument is an expression providing
/// [`DungeonDebug::get_debug_warning`]. Remaining arguments are forwarded
/// to Godot's `godot_warn!` macro.
///
/// Formatting arguments are evaluated only when output is enabled.
/// Import [`DungeonDebug`] at the invocation site when using its trait method.
///
/// Requires an initialized Godot engine when a warning is emitted.
///
/// # Examples
///
/// ```no_run
/// use metazelda_rs::utils::debug::{DungeonDebug, dungeon_warn};
///
/// struct Diagnostics;
///
/// impl DungeonDebug for Diagnostics {
///     fn get_debug_print(&self) -> bool { false }
///     fn get_debug_warning(&self) -> bool { true }
/// }
///
/// let diagnostics = Diagnostics;
///
/// // Call after Godot has initialized the extension.
/// dungeon_warn!(&diagnostics, "Retrying generation...");
/// ```
#[macro_export]
macro_rules! dungeon_warn {
        ($this:expr, $($arg:tt)*) => {{
            if $this.get_debug_warning() {
                $crate::utils::debug::godot_warn!($($arg)*);
            }
        }};
    }

/// Emits a Godot error when error output is enabled.
///
/// The first argument is an expression providing
/// [`DungeonDebug::get_debug_error`]. Remaining arguments are forwarded
/// to Godot's `godot_error!` macro.
///
/// Formatting arguments are evaluated only when output is enabled.
/// Import [`DungeonDebug`] at the invocation site when using its trait method.
///
/// Emitting an error does not itself return an error value or stop the caller.
/// Requires an initialized Godot engine when an error is emitted.
///
/// # Examples
///
/// ```no_run
/// use metazelda_rs::utils::debug::{DungeonDebug, dungeon_err};
///
/// struct Diagnostics;
///
/// impl DungeonDebug for Diagnostics {
///     fn get_debug_print(&self) -> bool { false }
///     fn get_debug_warning(&self) -> bool { false }
/// }
///
/// let diagnostics = Diagnostics;
///
/// // Error output is enabled by the trait's default implementation.
/// // Call after Godot has initialized the extension.
/// dungeon_err!(&diagnostics, "Dungeon generation failed");
/// ```
#[macro_export]
macro_rules! dungeon_err {
        ($this:expr, $($arg:tt)*) => {{
            if $this.get_debug_error() {
                $crate::utils::debug::godot_error!($($arg)*);
            }
        }};
    }

#[macro_export]
macro_rules! dungeon_verbose_print {
        ($this:expr, $($arg:tt)*) => {{
            if $this.get_debug_verbose() {
                $crate::utils::debug::godot_print!($($arg)*);
            }
        }};
    }

pub use crate::{
    dungeon_err, dungeon_print, dungeon_warn, impl_dungeon_debug, impl_generic_dungeon_debug,
};

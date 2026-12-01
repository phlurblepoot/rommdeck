// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'setup.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$RetroArchSaveStatus {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RetroArchSaveStatus);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RetroArchSaveStatus()';
}


}

/// @nodoc
class $RetroArchSaveStatusCopyWith<$Res>  {
$RetroArchSaveStatusCopyWith(RetroArchSaveStatus _, $Res Function(RetroArchSaveStatus) __);
}


/// Adds pattern-matching-related methods to [RetroArchSaveStatus].
extension RetroArchSaveStatusPatterns on RetroArchSaveStatus {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( RetroArchSaveStatus_NotNeeded value)?  notNeeded,TResult Function( RetroArchSaveStatus_NotInstalled value)?  notInstalled,TResult Function( RetroArchSaveStatus_Shared value)?  shared,TResult Function( RetroArchSaveStatus_Private value)?  private,TResult Function( RetroArchSaveStatus_Unknown value)?  unknown,TResult Function( RetroArchSaveStatus_Unreadable value)?  unreadable,TResult Function( RetroArchSaveStatus_Confirmed value)?  confirmed,required TResult orElse(),}){
final _that = this;
switch (_that) {
case RetroArchSaveStatus_NotNeeded() when notNeeded != null:
return notNeeded(_that);case RetroArchSaveStatus_NotInstalled() when notInstalled != null:
return notInstalled(_that);case RetroArchSaveStatus_Shared() when shared != null:
return shared(_that);case RetroArchSaveStatus_Private() when private != null:
return private(_that);case RetroArchSaveStatus_Unknown() when unknown != null:
return unknown(_that);case RetroArchSaveStatus_Unreadable() when unreadable != null:
return unreadable(_that);case RetroArchSaveStatus_Confirmed() when confirmed != null:
return confirmed(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( RetroArchSaveStatus_NotNeeded value)  notNeeded,required TResult Function( RetroArchSaveStatus_NotInstalled value)  notInstalled,required TResult Function( RetroArchSaveStatus_Shared value)  shared,required TResult Function( RetroArchSaveStatus_Private value)  private,required TResult Function( RetroArchSaveStatus_Unknown value)  unknown,required TResult Function( RetroArchSaveStatus_Unreadable value)  unreadable,required TResult Function( RetroArchSaveStatus_Confirmed value)  confirmed,}){
final _that = this;
switch (_that) {
case RetroArchSaveStatus_NotNeeded():
return notNeeded(_that);case RetroArchSaveStatus_NotInstalled():
return notInstalled(_that);case RetroArchSaveStatus_Shared():
return shared(_that);case RetroArchSaveStatus_Private():
return private(_that);case RetroArchSaveStatus_Unknown():
return unknown(_that);case RetroArchSaveStatus_Unreadable():
return unreadable(_that);case RetroArchSaveStatus_Confirmed():
return confirmed(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( RetroArchSaveStatus_NotNeeded value)?  notNeeded,TResult? Function( RetroArchSaveStatus_NotInstalled value)?  notInstalled,TResult? Function( RetroArchSaveStatus_Shared value)?  shared,TResult? Function( RetroArchSaveStatus_Private value)?  private,TResult? Function( RetroArchSaveStatus_Unknown value)?  unknown,TResult? Function( RetroArchSaveStatus_Unreadable value)?  unreadable,TResult? Function( RetroArchSaveStatus_Confirmed value)?  confirmed,}){
final _that = this;
switch (_that) {
case RetroArchSaveStatus_NotNeeded() when notNeeded != null:
return notNeeded(_that);case RetroArchSaveStatus_NotInstalled() when notInstalled != null:
return notInstalled(_that);case RetroArchSaveStatus_Shared() when shared != null:
return shared(_that);case RetroArchSaveStatus_Private() when private != null:
return private(_that);case RetroArchSaveStatus_Unknown() when unknown != null:
return unknown(_that);case RetroArchSaveStatus_Unreadable() when unreadable != null:
return unreadable(_that);case RetroArchSaveStatus_Confirmed() when confirmed != null:
return confirmed(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  notNeeded,TResult Function()?  notInstalled,TResult Function()?  shared,TResult Function()?  private,TResult Function()?  unknown,TResult Function( String reason)?  unreadable,TResult Function()?  confirmed,required TResult orElse(),}) {final _that = this;
switch (_that) {
case RetroArchSaveStatus_NotNeeded() when notNeeded != null:
return notNeeded();case RetroArchSaveStatus_NotInstalled() when notInstalled != null:
return notInstalled();case RetroArchSaveStatus_Shared() when shared != null:
return shared();case RetroArchSaveStatus_Private() when private != null:
return private();case RetroArchSaveStatus_Unknown() when unknown != null:
return unknown();case RetroArchSaveStatus_Unreadable() when unreadable != null:
return unreadable(_that.reason);case RetroArchSaveStatus_Confirmed() when confirmed != null:
return confirmed();case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  notNeeded,required TResult Function()  notInstalled,required TResult Function()  shared,required TResult Function()  private,required TResult Function()  unknown,required TResult Function( String reason)  unreadable,required TResult Function()  confirmed,}) {final _that = this;
switch (_that) {
case RetroArchSaveStatus_NotNeeded():
return notNeeded();case RetroArchSaveStatus_NotInstalled():
return notInstalled();case RetroArchSaveStatus_Shared():
return shared();case RetroArchSaveStatus_Private():
return private();case RetroArchSaveStatus_Unknown():
return unknown();case RetroArchSaveStatus_Unreadable():
return unreadable(_that.reason);case RetroArchSaveStatus_Confirmed():
return confirmed();}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  notNeeded,TResult? Function()?  notInstalled,TResult? Function()?  shared,TResult? Function()?  private,TResult? Function()?  unknown,TResult? Function( String reason)?  unreadable,TResult? Function()?  confirmed,}) {final _that = this;
switch (_that) {
case RetroArchSaveStatus_NotNeeded() when notNeeded != null:
return notNeeded();case RetroArchSaveStatus_NotInstalled() when notInstalled != null:
return notInstalled();case RetroArchSaveStatus_Shared() when shared != null:
return shared();case RetroArchSaveStatus_Private() when private != null:
return private();case RetroArchSaveStatus_Unknown() when unknown != null:
return unknown();case RetroArchSaveStatus_Unreadable() when unreadable != null:
return unreadable(_that.reason);case RetroArchSaveStatus_Confirmed() when confirmed != null:
return confirmed();case _:
  return null;

}
}

}

/// @nodoc


class RetroArchSaveStatus_NotNeeded extends RetroArchSaveStatus {
  const RetroArchSaveStatus_NotNeeded(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RetroArchSaveStatus_NotNeeded);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RetroArchSaveStatus.notNeeded()';
}


}




/// @nodoc


class RetroArchSaveStatus_NotInstalled extends RetroArchSaveStatus {
  const RetroArchSaveStatus_NotInstalled(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RetroArchSaveStatus_NotInstalled);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RetroArchSaveStatus.notInstalled()';
}


}




/// @nodoc


class RetroArchSaveStatus_Shared extends RetroArchSaveStatus {
  const RetroArchSaveStatus_Shared(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RetroArchSaveStatus_Shared);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RetroArchSaveStatus.shared()';
}


}




/// @nodoc


class RetroArchSaveStatus_Private extends RetroArchSaveStatus {
  const RetroArchSaveStatus_Private(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RetroArchSaveStatus_Private);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RetroArchSaveStatus.private()';
}


}




/// @nodoc


class RetroArchSaveStatus_Unknown extends RetroArchSaveStatus {
  const RetroArchSaveStatus_Unknown(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RetroArchSaveStatus_Unknown);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RetroArchSaveStatus.unknown()';
}


}




/// @nodoc


class RetroArchSaveStatus_Unreadable extends RetroArchSaveStatus {
  const RetroArchSaveStatus_Unreadable({required this.reason}): super._();
  

 final  String reason;

/// Create a copy of RetroArchSaveStatus
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RetroArchSaveStatus_UnreadableCopyWith<RetroArchSaveStatus_Unreadable> get copyWith => _$RetroArchSaveStatus_UnreadableCopyWithImpl<RetroArchSaveStatus_Unreadable>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RetroArchSaveStatus_Unreadable&&(identical(other.reason, reason) || other.reason == reason));
}


@override
int get hashCode {
    return Object.hash(runtimeType,reason);
}

@override
String toString() {
    return 'RetroArchSaveStatus.unreadable(reason: $reason)';
}


}

/// @nodoc
abstract mixin class $RetroArchSaveStatus_UnreadableCopyWith<$Res> implements $RetroArchSaveStatusCopyWith<$Res> {
  factory $RetroArchSaveStatus_UnreadableCopyWith(RetroArchSaveStatus_Unreadable value, $Res Function(RetroArchSaveStatus_Unreadable) _then) = _$RetroArchSaveStatus_UnreadableCopyWithImpl;
@useResult
$Res call({
 String reason
});




}
/// @nodoc
class _$RetroArchSaveStatus_UnreadableCopyWithImpl<$Res>
    implements $RetroArchSaveStatus_UnreadableCopyWith<$Res> {
  _$RetroArchSaveStatus_UnreadableCopyWithImpl(this._self, this._then);

  final RetroArchSaveStatus_Unreadable _self;
  final $Res Function(RetroArchSaveStatus_Unreadable) _then;

/// Create a copy of RetroArchSaveStatus
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? reason = null,}) {
  return _then(RetroArchSaveStatus_Unreadable(
reason: null == reason ? _self.reason : reason // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RetroArchSaveStatus_Confirmed extends RetroArchSaveStatus {
  const RetroArchSaveStatus_Confirmed(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RetroArchSaveStatus_Confirmed);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RetroArchSaveStatus.confirmed()';
}


}




// dart format on

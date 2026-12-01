// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'game.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$RestoreSaveResult {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RestoreSaveResult);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RestoreSaveResult()';
}


}

/// @nodoc
class $RestoreSaveResultCopyWith<$Res>  {
$RestoreSaveResultCopyWith(RestoreSaveResult _, $Res Function(RestoreSaveResult) __);
}


/// Adds pattern-matching-related methods to [RestoreSaveResult].
extension RestoreSaveResultPatterns on RestoreSaveResult {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( RestoreSaveResult_AlreadyCurrent value)?  alreadyCurrent,TResult Function( RestoreSaveResult_NotRestored value)?  notRestored,TResult Function( RestoreSaveResult_Synced value)?  synced,TResult Function( RestoreSaveResult_Waiting value)?  waiting,TResult Function( RestoreSaveResult_Conflict value)?  conflict,required TResult orElse(),}){
final _that = this;
switch (_that) {
case RestoreSaveResult_AlreadyCurrent() when alreadyCurrent != null:
return alreadyCurrent(_that);case RestoreSaveResult_NotRestored() when notRestored != null:
return notRestored(_that);case RestoreSaveResult_Synced() when synced != null:
return synced(_that);case RestoreSaveResult_Waiting() when waiting != null:
return waiting(_that);case RestoreSaveResult_Conflict() when conflict != null:
return conflict(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( RestoreSaveResult_AlreadyCurrent value)  alreadyCurrent,required TResult Function( RestoreSaveResult_NotRestored value)  notRestored,required TResult Function( RestoreSaveResult_Synced value)  synced,required TResult Function( RestoreSaveResult_Waiting value)  waiting,required TResult Function( RestoreSaveResult_Conflict value)  conflict,}){
final _that = this;
switch (_that) {
case RestoreSaveResult_AlreadyCurrent():
return alreadyCurrent(_that);case RestoreSaveResult_NotRestored():
return notRestored(_that);case RestoreSaveResult_Synced():
return synced(_that);case RestoreSaveResult_Waiting():
return waiting(_that);case RestoreSaveResult_Conflict():
return conflict(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( RestoreSaveResult_AlreadyCurrent value)?  alreadyCurrent,TResult? Function( RestoreSaveResult_NotRestored value)?  notRestored,TResult? Function( RestoreSaveResult_Synced value)?  synced,TResult? Function( RestoreSaveResult_Waiting value)?  waiting,TResult? Function( RestoreSaveResult_Conflict value)?  conflict,}){
final _that = this;
switch (_that) {
case RestoreSaveResult_AlreadyCurrent() when alreadyCurrent != null:
return alreadyCurrent(_that);case RestoreSaveResult_NotRestored() when notRestored != null:
return notRestored(_that);case RestoreSaveResult_Synced() when synced != null:
return synced(_that);case RestoreSaveResult_Waiting() when waiting != null:
return waiting(_that);case RestoreSaveResult_Conflict() when conflict != null:
return conflict(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  alreadyCurrent,TResult Function( SaveRestoreCheck why)?  notRestored,TResult Function()?  synced,TResult Function()?  waiting,TResult Function( ConflictInfo conflict)?  conflict,required TResult orElse(),}) {final _that = this;
switch (_that) {
case RestoreSaveResult_AlreadyCurrent() when alreadyCurrent != null:
return alreadyCurrent();case RestoreSaveResult_NotRestored() when notRestored != null:
return notRestored(_that.why);case RestoreSaveResult_Synced() when synced != null:
return synced();case RestoreSaveResult_Waiting() when waiting != null:
return waiting();case RestoreSaveResult_Conflict() when conflict != null:
return conflict(_that.conflict);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  alreadyCurrent,required TResult Function( SaveRestoreCheck why)  notRestored,required TResult Function()  synced,required TResult Function()  waiting,required TResult Function( ConflictInfo conflict)  conflict,}) {final _that = this;
switch (_that) {
case RestoreSaveResult_AlreadyCurrent():
return alreadyCurrent();case RestoreSaveResult_NotRestored():
return notRestored(_that.why);case RestoreSaveResult_Synced():
return synced();case RestoreSaveResult_Waiting():
return waiting();case RestoreSaveResult_Conflict():
return conflict(_that.conflict);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  alreadyCurrent,TResult? Function( SaveRestoreCheck why)?  notRestored,TResult? Function()?  synced,TResult? Function()?  waiting,TResult? Function( ConflictInfo conflict)?  conflict,}) {final _that = this;
switch (_that) {
case RestoreSaveResult_AlreadyCurrent() when alreadyCurrent != null:
return alreadyCurrent();case RestoreSaveResult_NotRestored() when notRestored != null:
return notRestored(_that.why);case RestoreSaveResult_Synced() when synced != null:
return synced();case RestoreSaveResult_Waiting() when waiting != null:
return waiting();case RestoreSaveResult_Conflict() when conflict != null:
return conflict(_that.conflict);case _:
  return null;

}
}

}

/// @nodoc


class RestoreSaveResult_AlreadyCurrent extends RestoreSaveResult {
  const RestoreSaveResult_AlreadyCurrent(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RestoreSaveResult_AlreadyCurrent);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RestoreSaveResult.alreadyCurrent()';
}


}




/// @nodoc


class RestoreSaveResult_NotRestored extends RestoreSaveResult {
  const RestoreSaveResult_NotRestored({required this.why}): super._();
  

 final  SaveRestoreCheck why;

/// Create a copy of RestoreSaveResult
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RestoreSaveResult_NotRestoredCopyWith<RestoreSaveResult_NotRestored> get copyWith => _$RestoreSaveResult_NotRestoredCopyWithImpl<RestoreSaveResult_NotRestored>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RestoreSaveResult_NotRestored&&(identical(other.why, why) || other.why == why));
}


@override
int get hashCode {
    return Object.hash(runtimeType,why);
}

@override
String toString() {
    return 'RestoreSaveResult.notRestored(why: $why)';
}


}

/// @nodoc
abstract mixin class $RestoreSaveResult_NotRestoredCopyWith<$Res> implements $RestoreSaveResultCopyWith<$Res> {
  factory $RestoreSaveResult_NotRestoredCopyWith(RestoreSaveResult_NotRestored value, $Res Function(RestoreSaveResult_NotRestored) _then) = _$RestoreSaveResult_NotRestoredCopyWithImpl;
@useResult
$Res call({
 SaveRestoreCheck why
});


$SaveRestoreCheckCopyWith<$Res> get why;

}
/// @nodoc
class _$RestoreSaveResult_NotRestoredCopyWithImpl<$Res>
    implements $RestoreSaveResult_NotRestoredCopyWith<$Res> {
  _$RestoreSaveResult_NotRestoredCopyWithImpl(this._self, this._then);

  final RestoreSaveResult_NotRestored _self;
  final $Res Function(RestoreSaveResult_NotRestored) _then;

/// Create a copy of RestoreSaveResult
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? why = null,}) {
  return _then(RestoreSaveResult_NotRestored(
why: null == why ? _self.why : why // ignore: cast_nullable_to_non_nullable
as SaveRestoreCheck,
  ));
}

/// Create a copy of RestoreSaveResult
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SaveRestoreCheckCopyWith<$Res> get why {
  
  return $SaveRestoreCheckCopyWith<$Res>(_self.why, (value) {
    return _then(_self.copyWith(why: value));
  });
}
}

/// @nodoc


class RestoreSaveResult_Synced extends RestoreSaveResult {
  const RestoreSaveResult_Synced(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RestoreSaveResult_Synced);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RestoreSaveResult.synced()';
}


}




/// @nodoc


class RestoreSaveResult_Waiting extends RestoreSaveResult {
  const RestoreSaveResult_Waiting(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RestoreSaveResult_Waiting);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'RestoreSaveResult.waiting()';
}


}




/// @nodoc


class RestoreSaveResult_Conflict extends RestoreSaveResult {
  const RestoreSaveResult_Conflict({required this.conflict}): super._();
  

 final  ConflictInfo conflict;

/// Create a copy of RestoreSaveResult
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RestoreSaveResult_ConflictCopyWith<RestoreSaveResult_Conflict> get copyWith => _$RestoreSaveResult_ConflictCopyWithImpl<RestoreSaveResult_Conflict>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is RestoreSaveResult_Conflict&&(identical(other.conflict, conflict) || other.conflict == conflict));
}


@override
int get hashCode {
    return Object.hash(runtimeType,conflict);
}

@override
String toString() {
    return 'RestoreSaveResult.conflict(conflict: $conflict)';
}


}

/// @nodoc
abstract mixin class $RestoreSaveResult_ConflictCopyWith<$Res> implements $RestoreSaveResultCopyWith<$Res> {
  factory $RestoreSaveResult_ConflictCopyWith(RestoreSaveResult_Conflict value, $Res Function(RestoreSaveResult_Conflict) _then) = _$RestoreSaveResult_ConflictCopyWithImpl;
@useResult
$Res call({
 ConflictInfo conflict
});




}
/// @nodoc
class _$RestoreSaveResult_ConflictCopyWithImpl<$Res>
    implements $RestoreSaveResult_ConflictCopyWith<$Res> {
  _$RestoreSaveResult_ConflictCopyWithImpl(this._self, this._then);

  final RestoreSaveResult_Conflict _self;
  final $Res Function(RestoreSaveResult_Conflict) _then;

/// Create a copy of RestoreSaveResult
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? conflict = null,}) {
  return _then(RestoreSaveResult_Conflict(
conflict: null == conflict ? _self.conflict : conflict // ignore: cast_nullable_to_non_nullable
as ConflictInfo,
  ));
}


}

/// @nodoc
mixin _$SaveFolderState {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveFolderState);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'SaveFolderState()';
}


}

/// @nodoc
class $SaveFolderStateCopyWith<$Res>  {
$SaveFolderStateCopyWith(SaveFolderState _, $Res Function(SaveFolderState) __);
}


/// Adds pattern-matching-related methods to [SaveFolderState].
extension SaveFolderStatePatterns on SaveFolderState {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( SaveFolderState_Ok value)?  ok,TResult Function( SaveFolderState_NoSaveSupport value)?  noSaveSupport,TResult Function( SaveFolderState_Unreadable value)?  unreadable,required TResult orElse(),}){
final _that = this;
switch (_that) {
case SaveFolderState_Ok() when ok != null:
return ok(_that);case SaveFolderState_NoSaveSupport() when noSaveSupport != null:
return noSaveSupport(_that);case SaveFolderState_Unreadable() when unreadable != null:
return unreadable(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( SaveFolderState_Ok value)  ok,required TResult Function( SaveFolderState_NoSaveSupport value)  noSaveSupport,required TResult Function( SaveFolderState_Unreadable value)  unreadable,}){
final _that = this;
switch (_that) {
case SaveFolderState_Ok():
return ok(_that);case SaveFolderState_NoSaveSupport():
return noSaveSupport(_that);case SaveFolderState_Unreadable():
return unreadable(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( SaveFolderState_Ok value)?  ok,TResult? Function( SaveFolderState_NoSaveSupport value)?  noSaveSupport,TResult? Function( SaveFolderState_Unreadable value)?  unreadable,}){
final _that = this;
switch (_that) {
case SaveFolderState_Ok() when ok != null:
return ok(_that);case SaveFolderState_NoSaveSupport() when noSaveSupport != null:
return noSaveSupport(_that);case SaveFolderState_Unreadable() when unreadable != null:
return unreadable(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  ok,TResult Function()?  noSaveSupport,TResult Function( String reason)?  unreadable,required TResult orElse(),}) {final _that = this;
switch (_that) {
case SaveFolderState_Ok() when ok != null:
return ok();case SaveFolderState_NoSaveSupport() when noSaveSupport != null:
return noSaveSupport();case SaveFolderState_Unreadable() when unreadable != null:
return unreadable(_that.reason);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  ok,required TResult Function()  noSaveSupport,required TResult Function( String reason)  unreadable,}) {final _that = this;
switch (_that) {
case SaveFolderState_Ok():
return ok();case SaveFolderState_NoSaveSupport():
return noSaveSupport();case SaveFolderState_Unreadable():
return unreadable(_that.reason);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  ok,TResult? Function()?  noSaveSupport,TResult? Function( String reason)?  unreadable,}) {final _that = this;
switch (_that) {
case SaveFolderState_Ok() when ok != null:
return ok();case SaveFolderState_NoSaveSupport() when noSaveSupport != null:
return noSaveSupport();case SaveFolderState_Unreadable() when unreadable != null:
return unreadable(_that.reason);case _:
  return null;

}
}

}

/// @nodoc


class SaveFolderState_Ok extends SaveFolderState {
  const SaveFolderState_Ok(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveFolderState_Ok);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'SaveFolderState.ok()';
}


}




/// @nodoc


class SaveFolderState_NoSaveSupport extends SaveFolderState {
  const SaveFolderState_NoSaveSupport(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveFolderState_NoSaveSupport);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'SaveFolderState.noSaveSupport()';
}


}




/// @nodoc


class SaveFolderState_Unreadable extends SaveFolderState {
  const SaveFolderState_Unreadable({required this.reason}): super._();
  

 final  String reason;

/// Create a copy of SaveFolderState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SaveFolderState_UnreadableCopyWith<SaveFolderState_Unreadable> get copyWith => _$SaveFolderState_UnreadableCopyWithImpl<SaveFolderState_Unreadable>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveFolderState_Unreadable&&(identical(other.reason, reason) || other.reason == reason));
}


@override
int get hashCode {
    return Object.hash(runtimeType,reason);
}

@override
String toString() {
    return 'SaveFolderState.unreadable(reason: $reason)';
}


}

/// @nodoc
abstract mixin class $SaveFolderState_UnreadableCopyWith<$Res> implements $SaveFolderStateCopyWith<$Res> {
  factory $SaveFolderState_UnreadableCopyWith(SaveFolderState_Unreadable value, $Res Function(SaveFolderState_Unreadable) _then) = _$SaveFolderState_UnreadableCopyWithImpl;
@useResult
$Res call({
 String reason
});




}
/// @nodoc
class _$SaveFolderState_UnreadableCopyWithImpl<$Res>
    implements $SaveFolderState_UnreadableCopyWith<$Res> {
  _$SaveFolderState_UnreadableCopyWithImpl(this._self, this._then);

  final SaveFolderState_Unreadable _self;
  final $Res Function(SaveFolderState_Unreadable) _then;

/// Create a copy of SaveFolderState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? reason = null,}) {
  return _then(SaveFolderState_Unreadable(
reason: null == reason ? _self.reason : reason // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$SaveRestoreCheck {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveRestoreCheck);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'SaveRestoreCheck()';
}


}

/// @nodoc
class $SaveRestoreCheckCopyWith<$Res>  {
$SaveRestoreCheckCopyWith(SaveRestoreCheck _, $Res Function(SaveRestoreCheck) __);
}


/// Adds pattern-matching-related methods to [SaveRestoreCheck].
extension SaveRestoreCheckPatterns on SaveRestoreCheck {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( SaveRestoreCheck_Available value)?  available,TResult Function( SaveRestoreCheck_AlreadyCurrent value)?  alreadyCurrent,TResult Function( SaveRestoreCheck_Running value)?  running,TResult Function( SaveRestoreCheck_NoSaveFolder value)?  noSaveFolder,TResult Function( SaveRestoreCheck_Unreadable value)?  unreadable,TResult Function( SaveRestoreCheck_OtherEmulator value)?  otherEmulator,TResult Function( SaveRestoreCheck_ConflictOpen value)?  conflictOpen,required TResult orElse(),}){
final _that = this;
switch (_that) {
case SaveRestoreCheck_Available() when available != null:
return available(_that);case SaveRestoreCheck_AlreadyCurrent() when alreadyCurrent != null:
return alreadyCurrent(_that);case SaveRestoreCheck_Running() when running != null:
return running(_that);case SaveRestoreCheck_NoSaveFolder() when noSaveFolder != null:
return noSaveFolder(_that);case SaveRestoreCheck_Unreadable() when unreadable != null:
return unreadable(_that);case SaveRestoreCheck_OtherEmulator() when otherEmulator != null:
return otherEmulator(_that);case SaveRestoreCheck_ConflictOpen() when conflictOpen != null:
return conflictOpen(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( SaveRestoreCheck_Available value)  available,required TResult Function( SaveRestoreCheck_AlreadyCurrent value)  alreadyCurrent,required TResult Function( SaveRestoreCheck_Running value)  running,required TResult Function( SaveRestoreCheck_NoSaveFolder value)  noSaveFolder,required TResult Function( SaveRestoreCheck_Unreadable value)  unreadable,required TResult Function( SaveRestoreCheck_OtherEmulator value)  otherEmulator,required TResult Function( SaveRestoreCheck_ConflictOpen value)  conflictOpen,}){
final _that = this;
switch (_that) {
case SaveRestoreCheck_Available():
return available(_that);case SaveRestoreCheck_AlreadyCurrent():
return alreadyCurrent(_that);case SaveRestoreCheck_Running():
return running(_that);case SaveRestoreCheck_NoSaveFolder():
return noSaveFolder(_that);case SaveRestoreCheck_Unreadable():
return unreadable(_that);case SaveRestoreCheck_OtherEmulator():
return otherEmulator(_that);case SaveRestoreCheck_ConflictOpen():
return conflictOpen(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( SaveRestoreCheck_Available value)?  available,TResult? Function( SaveRestoreCheck_AlreadyCurrent value)?  alreadyCurrent,TResult? Function( SaveRestoreCheck_Running value)?  running,TResult? Function( SaveRestoreCheck_NoSaveFolder value)?  noSaveFolder,TResult? Function( SaveRestoreCheck_Unreadable value)?  unreadable,TResult? Function( SaveRestoreCheck_OtherEmulator value)?  otherEmulator,TResult? Function( SaveRestoreCheck_ConflictOpen value)?  conflictOpen,}){
final _that = this;
switch (_that) {
case SaveRestoreCheck_Available() when available != null:
return available(_that);case SaveRestoreCheck_AlreadyCurrent() when alreadyCurrent != null:
return alreadyCurrent(_that);case SaveRestoreCheck_Running() when running != null:
return running(_that);case SaveRestoreCheck_NoSaveFolder() when noSaveFolder != null:
return noSaveFolder(_that);case SaveRestoreCheck_Unreadable() when unreadable != null:
return unreadable(_that);case SaveRestoreCheck_OtherEmulator() when otherEmulator != null:
return otherEmulator(_that);case SaveRestoreCheck_ConflictOpen() when conflictOpen != null:
return conflictOpen(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( bool otherSlot)?  available,TResult Function()?  alreadyCurrent,TResult Function()?  running,TResult Function()?  noSaveFolder,TResult Function( String reason)?  unreadable,TResult Function( String versionEmulator,  String currentEmulator)?  otherEmulator,TResult Function()?  conflictOpen,required TResult orElse(),}) {final _that = this;
switch (_that) {
case SaveRestoreCheck_Available() when available != null:
return available(_that.otherSlot);case SaveRestoreCheck_AlreadyCurrent() when alreadyCurrent != null:
return alreadyCurrent();case SaveRestoreCheck_Running() when running != null:
return running();case SaveRestoreCheck_NoSaveFolder() when noSaveFolder != null:
return noSaveFolder();case SaveRestoreCheck_Unreadable() when unreadable != null:
return unreadable(_that.reason);case SaveRestoreCheck_OtherEmulator() when otherEmulator != null:
return otherEmulator(_that.versionEmulator,_that.currentEmulator);case SaveRestoreCheck_ConflictOpen() when conflictOpen != null:
return conflictOpen();case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( bool otherSlot)  available,required TResult Function()  alreadyCurrent,required TResult Function()  running,required TResult Function()  noSaveFolder,required TResult Function( String reason)  unreadable,required TResult Function( String versionEmulator,  String currentEmulator)  otherEmulator,required TResult Function()  conflictOpen,}) {final _that = this;
switch (_that) {
case SaveRestoreCheck_Available():
return available(_that.otherSlot);case SaveRestoreCheck_AlreadyCurrent():
return alreadyCurrent();case SaveRestoreCheck_Running():
return running();case SaveRestoreCheck_NoSaveFolder():
return noSaveFolder();case SaveRestoreCheck_Unreadable():
return unreadable(_that.reason);case SaveRestoreCheck_OtherEmulator():
return otherEmulator(_that.versionEmulator,_that.currentEmulator);case SaveRestoreCheck_ConflictOpen():
return conflictOpen();}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( bool otherSlot)?  available,TResult? Function()?  alreadyCurrent,TResult? Function()?  running,TResult? Function()?  noSaveFolder,TResult? Function( String reason)?  unreadable,TResult? Function( String versionEmulator,  String currentEmulator)?  otherEmulator,TResult? Function()?  conflictOpen,}) {final _that = this;
switch (_that) {
case SaveRestoreCheck_Available() when available != null:
return available(_that.otherSlot);case SaveRestoreCheck_AlreadyCurrent() when alreadyCurrent != null:
return alreadyCurrent();case SaveRestoreCheck_Running() when running != null:
return running();case SaveRestoreCheck_NoSaveFolder() when noSaveFolder != null:
return noSaveFolder();case SaveRestoreCheck_Unreadable() when unreadable != null:
return unreadable(_that.reason);case SaveRestoreCheck_OtherEmulator() when otherEmulator != null:
return otherEmulator(_that.versionEmulator,_that.currentEmulator);case SaveRestoreCheck_ConflictOpen() when conflictOpen != null:
return conflictOpen();case _:
  return null;

}
}

}

/// @nodoc


class SaveRestoreCheck_Available extends SaveRestoreCheck {
  const SaveRestoreCheck_Available({required this.otherSlot}): super._();
  

 final  bool otherSlot;

/// Create a copy of SaveRestoreCheck
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SaveRestoreCheck_AvailableCopyWith<SaveRestoreCheck_Available> get copyWith => _$SaveRestoreCheck_AvailableCopyWithImpl<SaveRestoreCheck_Available>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveRestoreCheck_Available&&(identical(other.otherSlot, otherSlot) || other.otherSlot == otherSlot));
}


@override
int get hashCode {
    return Object.hash(runtimeType,otherSlot);
}

@override
String toString() {
    return 'SaveRestoreCheck.available(otherSlot: $otherSlot)';
}


}

/// @nodoc
abstract mixin class $SaveRestoreCheck_AvailableCopyWith<$Res> implements $SaveRestoreCheckCopyWith<$Res> {
  factory $SaveRestoreCheck_AvailableCopyWith(SaveRestoreCheck_Available value, $Res Function(SaveRestoreCheck_Available) _then) = _$SaveRestoreCheck_AvailableCopyWithImpl;
@useResult
$Res call({
 bool otherSlot
});




}
/// @nodoc
class _$SaveRestoreCheck_AvailableCopyWithImpl<$Res>
    implements $SaveRestoreCheck_AvailableCopyWith<$Res> {
  _$SaveRestoreCheck_AvailableCopyWithImpl(this._self, this._then);

  final SaveRestoreCheck_Available _self;
  final $Res Function(SaveRestoreCheck_Available) _then;

/// Create a copy of SaveRestoreCheck
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? otherSlot = null,}) {
  return _then(SaveRestoreCheck_Available(
otherSlot: null == otherSlot ? _self.otherSlot : otherSlot // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc


class SaveRestoreCheck_AlreadyCurrent extends SaveRestoreCheck {
  const SaveRestoreCheck_AlreadyCurrent(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveRestoreCheck_AlreadyCurrent);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'SaveRestoreCheck.alreadyCurrent()';
}


}




/// @nodoc


class SaveRestoreCheck_Running extends SaveRestoreCheck {
  const SaveRestoreCheck_Running(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveRestoreCheck_Running);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'SaveRestoreCheck.running()';
}


}




/// @nodoc


class SaveRestoreCheck_NoSaveFolder extends SaveRestoreCheck {
  const SaveRestoreCheck_NoSaveFolder(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveRestoreCheck_NoSaveFolder);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'SaveRestoreCheck.noSaveFolder()';
}


}




/// @nodoc


class SaveRestoreCheck_Unreadable extends SaveRestoreCheck {
  const SaveRestoreCheck_Unreadable({required this.reason}): super._();
  

 final  String reason;

/// Create a copy of SaveRestoreCheck
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SaveRestoreCheck_UnreadableCopyWith<SaveRestoreCheck_Unreadable> get copyWith => _$SaveRestoreCheck_UnreadableCopyWithImpl<SaveRestoreCheck_Unreadable>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveRestoreCheck_Unreadable&&(identical(other.reason, reason) || other.reason == reason));
}


@override
int get hashCode {
    return Object.hash(runtimeType,reason);
}

@override
String toString() {
    return 'SaveRestoreCheck.unreadable(reason: $reason)';
}


}

/// @nodoc
abstract mixin class $SaveRestoreCheck_UnreadableCopyWith<$Res> implements $SaveRestoreCheckCopyWith<$Res> {
  factory $SaveRestoreCheck_UnreadableCopyWith(SaveRestoreCheck_Unreadable value, $Res Function(SaveRestoreCheck_Unreadable) _then) = _$SaveRestoreCheck_UnreadableCopyWithImpl;
@useResult
$Res call({
 String reason
});




}
/// @nodoc
class _$SaveRestoreCheck_UnreadableCopyWithImpl<$Res>
    implements $SaveRestoreCheck_UnreadableCopyWith<$Res> {
  _$SaveRestoreCheck_UnreadableCopyWithImpl(this._self, this._then);

  final SaveRestoreCheck_Unreadable _self;
  final $Res Function(SaveRestoreCheck_Unreadable) _then;

/// Create a copy of SaveRestoreCheck
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? reason = null,}) {
  return _then(SaveRestoreCheck_Unreadable(
reason: null == reason ? _self.reason : reason // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class SaveRestoreCheck_OtherEmulator extends SaveRestoreCheck {
  const SaveRestoreCheck_OtherEmulator({required this.versionEmulator, required this.currentEmulator}): super._();
  

 final  String versionEmulator;
 final  String currentEmulator;

/// Create a copy of SaveRestoreCheck
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SaveRestoreCheck_OtherEmulatorCopyWith<SaveRestoreCheck_OtherEmulator> get copyWith => _$SaveRestoreCheck_OtherEmulatorCopyWithImpl<SaveRestoreCheck_OtherEmulator>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveRestoreCheck_OtherEmulator&&(identical(other.versionEmulator, versionEmulator) || other.versionEmulator == versionEmulator)&&(identical(other.currentEmulator, currentEmulator) || other.currentEmulator == currentEmulator));
}


@override
int get hashCode {
    return Object.hash(runtimeType,versionEmulator,currentEmulator);
}

@override
String toString() {
    return 'SaveRestoreCheck.otherEmulator(versionEmulator: $versionEmulator, currentEmulator: $currentEmulator)';
}


}

/// @nodoc
abstract mixin class $SaveRestoreCheck_OtherEmulatorCopyWith<$Res> implements $SaveRestoreCheckCopyWith<$Res> {
  factory $SaveRestoreCheck_OtherEmulatorCopyWith(SaveRestoreCheck_OtherEmulator value, $Res Function(SaveRestoreCheck_OtherEmulator) _then) = _$SaveRestoreCheck_OtherEmulatorCopyWithImpl;
@useResult
$Res call({
 String versionEmulator, String currentEmulator
});




}
/// @nodoc
class _$SaveRestoreCheck_OtherEmulatorCopyWithImpl<$Res>
    implements $SaveRestoreCheck_OtherEmulatorCopyWith<$Res> {
  _$SaveRestoreCheck_OtherEmulatorCopyWithImpl(this._self, this._then);

  final SaveRestoreCheck_OtherEmulator _self;
  final $Res Function(SaveRestoreCheck_OtherEmulator) _then;

/// Create a copy of SaveRestoreCheck
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? versionEmulator = null,Object? currentEmulator = null,}) {
  return _then(SaveRestoreCheck_OtherEmulator(
versionEmulator: null == versionEmulator ? _self.versionEmulator : versionEmulator // ignore: cast_nullable_to_non_nullable
as String,currentEmulator: null == currentEmulator ? _self.currentEmulator : currentEmulator // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class SaveRestoreCheck_ConflictOpen extends SaveRestoreCheck {
  const SaveRestoreCheck_ConflictOpen(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SaveRestoreCheck_ConflictOpen);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'SaveRestoreCheck.conflictOpen()';
}


}




// dart format on

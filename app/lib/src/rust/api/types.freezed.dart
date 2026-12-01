// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'types.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$AppEvent {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'AppEvent()';
}


}

/// @nodoc
class $AppEventCopyWith<$Res>  {
$AppEventCopyWith(AppEvent _, $Res Function(AppEvent) __);
}


/// Adds pattern-matching-related methods to [AppEvent].
extension AppEventPatterns on AppEvent {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( AppEvent_LibraryChanged value)?  libraryChanged,TResult Function( AppEvent_StatusChanged value)?  statusChanged,TResult Function( AppEvent_DownloadProgress value)?  downloadProgress,TResult Function( AppEvent_InstallChanged value)?  installChanged,TResult Function( AppEvent_DownloadFinished value)?  downloadFinished,TResult Function( AppEvent_SyncChanged value)?  syncChanged,TResult Function( AppEvent_ConflictDetected value)?  conflictDetected,TResult Function( AppEvent_SessionStarted value)?  sessionStarted,TResult Function( AppEvent_SessionEnded value)?  sessionEnded,TResult Function( AppEvent_Notice value)?  notice,TResult Function( AppEvent_Nav value)?  nav,TResult Function( AppEvent_DeviceStatusChanged value)?  deviceStatusChanged,TResult Function( AppEvent_ControllerChanged value)?  controllerChanged,required TResult orElse(),}){
final _that = this;
switch (_that) {
case AppEvent_LibraryChanged() when libraryChanged != null:
return libraryChanged(_that);case AppEvent_StatusChanged() when statusChanged != null:
return statusChanged(_that);case AppEvent_DownloadProgress() when downloadProgress != null:
return downloadProgress(_that);case AppEvent_InstallChanged() when installChanged != null:
return installChanged(_that);case AppEvent_DownloadFinished() when downloadFinished != null:
return downloadFinished(_that);case AppEvent_SyncChanged() when syncChanged != null:
return syncChanged(_that);case AppEvent_ConflictDetected() when conflictDetected != null:
return conflictDetected(_that);case AppEvent_SessionStarted() when sessionStarted != null:
return sessionStarted(_that);case AppEvent_SessionEnded() when sessionEnded != null:
return sessionEnded(_that);case AppEvent_Notice() when notice != null:
return notice(_that);case AppEvent_Nav() when nav != null:
return nav(_that);case AppEvent_DeviceStatusChanged() when deviceStatusChanged != null:
return deviceStatusChanged(_that);case AppEvent_ControllerChanged() when controllerChanged != null:
return controllerChanged(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( AppEvent_LibraryChanged value)  libraryChanged,required TResult Function( AppEvent_StatusChanged value)  statusChanged,required TResult Function( AppEvent_DownloadProgress value)  downloadProgress,required TResult Function( AppEvent_InstallChanged value)  installChanged,required TResult Function( AppEvent_DownloadFinished value)  downloadFinished,required TResult Function( AppEvent_SyncChanged value)  syncChanged,required TResult Function( AppEvent_ConflictDetected value)  conflictDetected,required TResult Function( AppEvent_SessionStarted value)  sessionStarted,required TResult Function( AppEvent_SessionEnded value)  sessionEnded,required TResult Function( AppEvent_Notice value)  notice,required TResult Function( AppEvent_Nav value)  nav,required TResult Function( AppEvent_DeviceStatusChanged value)  deviceStatusChanged,required TResult Function( AppEvent_ControllerChanged value)  controllerChanged,}){
final _that = this;
switch (_that) {
case AppEvent_LibraryChanged():
return libraryChanged(_that);case AppEvent_StatusChanged():
return statusChanged(_that);case AppEvent_DownloadProgress():
return downloadProgress(_that);case AppEvent_InstallChanged():
return installChanged(_that);case AppEvent_DownloadFinished():
return downloadFinished(_that);case AppEvent_SyncChanged():
return syncChanged(_that);case AppEvent_ConflictDetected():
return conflictDetected(_that);case AppEvent_SessionStarted():
return sessionStarted(_that);case AppEvent_SessionEnded():
return sessionEnded(_that);case AppEvent_Notice():
return notice(_that);case AppEvent_Nav():
return nav(_that);case AppEvent_DeviceStatusChanged():
return deviceStatusChanged(_that);case AppEvent_ControllerChanged():
return controllerChanged(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( AppEvent_LibraryChanged value)?  libraryChanged,TResult? Function( AppEvent_StatusChanged value)?  statusChanged,TResult? Function( AppEvent_DownloadProgress value)?  downloadProgress,TResult? Function( AppEvent_InstallChanged value)?  installChanged,TResult? Function( AppEvent_DownloadFinished value)?  downloadFinished,TResult? Function( AppEvent_SyncChanged value)?  syncChanged,TResult? Function( AppEvent_ConflictDetected value)?  conflictDetected,TResult? Function( AppEvent_SessionStarted value)?  sessionStarted,TResult? Function( AppEvent_SessionEnded value)?  sessionEnded,TResult? Function( AppEvent_Notice value)?  notice,TResult? Function( AppEvent_Nav value)?  nav,TResult? Function( AppEvent_DeviceStatusChanged value)?  deviceStatusChanged,TResult? Function( AppEvent_ControllerChanged value)?  controllerChanged,}){
final _that = this;
switch (_that) {
case AppEvent_LibraryChanged() when libraryChanged != null:
return libraryChanged(_that);case AppEvent_StatusChanged() when statusChanged != null:
return statusChanged(_that);case AppEvent_DownloadProgress() when downloadProgress != null:
return downloadProgress(_that);case AppEvent_InstallChanged() when installChanged != null:
return installChanged(_that);case AppEvent_DownloadFinished() when downloadFinished != null:
return downloadFinished(_that);case AppEvent_SyncChanged() when syncChanged != null:
return syncChanged(_that);case AppEvent_ConflictDetected() when conflictDetected != null:
return conflictDetected(_that);case AppEvent_SessionStarted() when sessionStarted != null:
return sessionStarted(_that);case AppEvent_SessionEnded() when sessionEnded != null:
return sessionEnded(_that);case AppEvent_Notice() when notice != null:
return notice(_that);case AppEvent_Nav() when nav != null:
return nav(_that);case AppEvent_DeviceStatusChanged() when deviceStatusChanged != null:
return deviceStatusChanged(_that);case AppEvent_ControllerChanged() when controllerChanged != null:
return controllerChanged(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  libraryChanged,TResult Function( AppStatus status)?  statusChanged,TResult Function( PlatformInt64 gameId,  BigInt received,  BigInt total,  BigInt? bytesPerSec,  BigInt? etaSecs)?  downloadProgress,TResult Function( PlatformInt64 gameId)?  installChanged,TResult Function( PlatformInt64 gameId,  String gameName)?  downloadFinished,TResult Function( PlatformInt64? gameId)?  syncChanged,TResult Function( ConflictInfo conflict)?  conflictDetected,TResult Function( PlatformInt64 gameId)?  sessionStarted,TResult Function( PlatformInt64 gameId)?  sessionEnded,TResult Function( NoticeLevel level,  String message)?  notice,TResult Function( NavAction action)?  nav,TResult Function( DeviceStatus status)?  deviceStatusChanged,TResult Function( ControllerStatus controller)?  controllerChanged,required TResult orElse(),}) {final _that = this;
switch (_that) {
case AppEvent_LibraryChanged() when libraryChanged != null:
return libraryChanged();case AppEvent_StatusChanged() when statusChanged != null:
return statusChanged(_that.status);case AppEvent_DownloadProgress() when downloadProgress != null:
return downloadProgress(_that.gameId,_that.received,_that.total,_that.bytesPerSec,_that.etaSecs);case AppEvent_InstallChanged() when installChanged != null:
return installChanged(_that.gameId);case AppEvent_DownloadFinished() when downloadFinished != null:
return downloadFinished(_that.gameId,_that.gameName);case AppEvent_SyncChanged() when syncChanged != null:
return syncChanged(_that.gameId);case AppEvent_ConflictDetected() when conflictDetected != null:
return conflictDetected(_that.conflict);case AppEvent_SessionStarted() when sessionStarted != null:
return sessionStarted(_that.gameId);case AppEvent_SessionEnded() when sessionEnded != null:
return sessionEnded(_that.gameId);case AppEvent_Notice() when notice != null:
return notice(_that.level,_that.message);case AppEvent_Nav() when nav != null:
return nav(_that.action);case AppEvent_DeviceStatusChanged() when deviceStatusChanged != null:
return deviceStatusChanged(_that.status);case AppEvent_ControllerChanged() when controllerChanged != null:
return controllerChanged(_that.controller);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  libraryChanged,required TResult Function( AppStatus status)  statusChanged,required TResult Function( PlatformInt64 gameId,  BigInt received,  BigInt total,  BigInt? bytesPerSec,  BigInt? etaSecs)  downloadProgress,required TResult Function( PlatformInt64 gameId)  installChanged,required TResult Function( PlatformInt64 gameId,  String gameName)  downloadFinished,required TResult Function( PlatformInt64? gameId)  syncChanged,required TResult Function( ConflictInfo conflict)  conflictDetected,required TResult Function( PlatformInt64 gameId)  sessionStarted,required TResult Function( PlatformInt64 gameId)  sessionEnded,required TResult Function( NoticeLevel level,  String message)  notice,required TResult Function( NavAction action)  nav,required TResult Function( DeviceStatus status)  deviceStatusChanged,required TResult Function( ControllerStatus controller)  controllerChanged,}) {final _that = this;
switch (_that) {
case AppEvent_LibraryChanged():
return libraryChanged();case AppEvent_StatusChanged():
return statusChanged(_that.status);case AppEvent_DownloadProgress():
return downloadProgress(_that.gameId,_that.received,_that.total,_that.bytesPerSec,_that.etaSecs);case AppEvent_InstallChanged():
return installChanged(_that.gameId);case AppEvent_DownloadFinished():
return downloadFinished(_that.gameId,_that.gameName);case AppEvent_SyncChanged():
return syncChanged(_that.gameId);case AppEvent_ConflictDetected():
return conflictDetected(_that.conflict);case AppEvent_SessionStarted():
return sessionStarted(_that.gameId);case AppEvent_SessionEnded():
return sessionEnded(_that.gameId);case AppEvent_Notice():
return notice(_that.level,_that.message);case AppEvent_Nav():
return nav(_that.action);case AppEvent_DeviceStatusChanged():
return deviceStatusChanged(_that.status);case AppEvent_ControllerChanged():
return controllerChanged(_that.controller);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  libraryChanged,TResult? Function( AppStatus status)?  statusChanged,TResult? Function( PlatformInt64 gameId,  BigInt received,  BigInt total,  BigInt? bytesPerSec,  BigInt? etaSecs)?  downloadProgress,TResult? Function( PlatformInt64 gameId)?  installChanged,TResult? Function( PlatformInt64 gameId,  String gameName)?  downloadFinished,TResult? Function( PlatformInt64? gameId)?  syncChanged,TResult? Function( ConflictInfo conflict)?  conflictDetected,TResult? Function( PlatformInt64 gameId)?  sessionStarted,TResult? Function( PlatformInt64 gameId)?  sessionEnded,TResult? Function( NoticeLevel level,  String message)?  notice,TResult? Function( NavAction action)?  nav,TResult? Function( DeviceStatus status)?  deviceStatusChanged,TResult? Function( ControllerStatus controller)?  controllerChanged,}) {final _that = this;
switch (_that) {
case AppEvent_LibraryChanged() when libraryChanged != null:
return libraryChanged();case AppEvent_StatusChanged() when statusChanged != null:
return statusChanged(_that.status);case AppEvent_DownloadProgress() when downloadProgress != null:
return downloadProgress(_that.gameId,_that.received,_that.total,_that.bytesPerSec,_that.etaSecs);case AppEvent_InstallChanged() when installChanged != null:
return installChanged(_that.gameId);case AppEvent_DownloadFinished() when downloadFinished != null:
return downloadFinished(_that.gameId,_that.gameName);case AppEvent_SyncChanged() when syncChanged != null:
return syncChanged(_that.gameId);case AppEvent_ConflictDetected() when conflictDetected != null:
return conflictDetected(_that.conflict);case AppEvent_SessionStarted() when sessionStarted != null:
return sessionStarted(_that.gameId);case AppEvent_SessionEnded() when sessionEnded != null:
return sessionEnded(_that.gameId);case AppEvent_Notice() when notice != null:
return notice(_that.level,_that.message);case AppEvent_Nav() when nav != null:
return nav(_that.action);case AppEvent_DeviceStatusChanged() when deviceStatusChanged != null:
return deviceStatusChanged(_that.status);case AppEvent_ControllerChanged() when controllerChanged != null:
return controllerChanged(_that.controller);case _:
  return null;

}
}

}

/// @nodoc


class AppEvent_LibraryChanged extends AppEvent {
  const AppEvent_LibraryChanged(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_LibraryChanged);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'AppEvent.libraryChanged()';
}


}




/// @nodoc


class AppEvent_StatusChanged extends AppEvent {
  const AppEvent_StatusChanged({required this.status}): super._();
  

 final  AppStatus status;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_StatusChangedCopyWith<AppEvent_StatusChanged> get copyWith => _$AppEvent_StatusChangedCopyWithImpl<AppEvent_StatusChanged>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_StatusChanged&&(identical(other.status, status) || other.status == status));
}


@override
int get hashCode {
    return Object.hash(runtimeType,status);
}

@override
String toString() {
    return 'AppEvent.statusChanged(status: $status)';
}


}

/// @nodoc
abstract mixin class $AppEvent_StatusChangedCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_StatusChangedCopyWith(AppEvent_StatusChanged value, $Res Function(AppEvent_StatusChanged) _then) = _$AppEvent_StatusChangedCopyWithImpl;
@useResult
$Res call({
 AppStatus status
});




}
/// @nodoc
class _$AppEvent_StatusChangedCopyWithImpl<$Res>
    implements $AppEvent_StatusChangedCopyWith<$Res> {
  _$AppEvent_StatusChangedCopyWithImpl(this._self, this._then);

  final AppEvent_StatusChanged _self;
  final $Res Function(AppEvent_StatusChanged) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? status = null,}) {
  return _then(AppEvent_StatusChanged(
status: null == status ? _self.status : status // ignore: cast_nullable_to_non_nullable
as AppStatus,
  ));
}


}

/// @nodoc


class AppEvent_DownloadProgress extends AppEvent {
  const AppEvent_DownloadProgress({required this.gameId, required this.received, required this.total, this.bytesPerSec, this.etaSecs}): super._();
  

 final  PlatformInt64 gameId;
 final  BigInt received;
 final  BigInt total;
 final  BigInt? bytesPerSec;
 final  BigInt? etaSecs;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_DownloadProgressCopyWith<AppEvent_DownloadProgress> get copyWith => _$AppEvent_DownloadProgressCopyWithImpl<AppEvent_DownloadProgress>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_DownloadProgress&&(identical(other.gameId, gameId) || other.gameId == gameId)&&(identical(other.received, received) || other.received == received)&&(identical(other.total, total) || other.total == total)&&(identical(other.bytesPerSec, bytesPerSec) || other.bytesPerSec == bytesPerSec)&&(identical(other.etaSecs, etaSecs) || other.etaSecs == etaSecs));
}


@override
int get hashCode {
    return Object.hash(runtimeType,gameId,received,total,bytesPerSec,etaSecs);
}

@override
String toString() {
    return 'AppEvent.downloadProgress(gameId: $gameId, received: $received, total: $total, bytesPerSec: $bytesPerSec, etaSecs: $etaSecs)';
}


}

/// @nodoc
abstract mixin class $AppEvent_DownloadProgressCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_DownloadProgressCopyWith(AppEvent_DownloadProgress value, $Res Function(AppEvent_DownloadProgress) _then) = _$AppEvent_DownloadProgressCopyWithImpl;
@useResult
$Res call({
 PlatformInt64 gameId, BigInt received, BigInt total, BigInt? bytesPerSec, BigInt? etaSecs
});




}
/// @nodoc
class _$AppEvent_DownloadProgressCopyWithImpl<$Res>
    implements $AppEvent_DownloadProgressCopyWith<$Res> {
  _$AppEvent_DownloadProgressCopyWithImpl(this._self, this._then);

  final AppEvent_DownloadProgress _self;
  final $Res Function(AppEvent_DownloadProgress) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? gameId = null,Object? received = null,Object? total = null,Object? bytesPerSec = freezed,Object? etaSecs = freezed,}) {
  return _then(AppEvent_DownloadProgress(
gameId: null == gameId ? _self.gameId : gameId // ignore: cast_nullable_to_non_nullable
as PlatformInt64,received: null == received ? _self.received : received // ignore: cast_nullable_to_non_nullable
as BigInt,total: null == total ? _self.total : total // ignore: cast_nullable_to_non_nullable
as BigInt,bytesPerSec: freezed == bytesPerSec ? _self.bytesPerSec : bytesPerSec // ignore: cast_nullable_to_non_nullable
as BigInt?,etaSecs: freezed == etaSecs ? _self.etaSecs : etaSecs // ignore: cast_nullable_to_non_nullable
as BigInt?,
  ));
}


}

/// @nodoc


class AppEvent_InstallChanged extends AppEvent {
  const AppEvent_InstallChanged({required this.gameId}): super._();
  

 final  PlatformInt64 gameId;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_InstallChangedCopyWith<AppEvent_InstallChanged> get copyWith => _$AppEvent_InstallChangedCopyWithImpl<AppEvent_InstallChanged>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_InstallChanged&&(identical(other.gameId, gameId) || other.gameId == gameId));
}


@override
int get hashCode {
    return Object.hash(runtimeType,gameId);
}

@override
String toString() {
    return 'AppEvent.installChanged(gameId: $gameId)';
}


}

/// @nodoc
abstract mixin class $AppEvent_InstallChangedCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_InstallChangedCopyWith(AppEvent_InstallChanged value, $Res Function(AppEvent_InstallChanged) _then) = _$AppEvent_InstallChangedCopyWithImpl;
@useResult
$Res call({
 PlatformInt64 gameId
});




}
/// @nodoc
class _$AppEvent_InstallChangedCopyWithImpl<$Res>
    implements $AppEvent_InstallChangedCopyWith<$Res> {
  _$AppEvent_InstallChangedCopyWithImpl(this._self, this._then);

  final AppEvent_InstallChanged _self;
  final $Res Function(AppEvent_InstallChanged) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? gameId = null,}) {
  return _then(AppEvent_InstallChanged(
gameId: null == gameId ? _self.gameId : gameId // ignore: cast_nullable_to_non_nullable
as PlatformInt64,
  ));
}


}

/// @nodoc


class AppEvent_DownloadFinished extends AppEvent {
  const AppEvent_DownloadFinished({required this.gameId, required this.gameName}): super._();
  

 final  PlatformInt64 gameId;
 final  String gameName;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_DownloadFinishedCopyWith<AppEvent_DownloadFinished> get copyWith => _$AppEvent_DownloadFinishedCopyWithImpl<AppEvent_DownloadFinished>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_DownloadFinished&&(identical(other.gameId, gameId) || other.gameId == gameId)&&(identical(other.gameName, gameName) || other.gameName == gameName));
}


@override
int get hashCode {
    return Object.hash(runtimeType,gameId,gameName);
}

@override
String toString() {
    return 'AppEvent.downloadFinished(gameId: $gameId, gameName: $gameName)';
}


}

/// @nodoc
abstract mixin class $AppEvent_DownloadFinishedCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_DownloadFinishedCopyWith(AppEvent_DownloadFinished value, $Res Function(AppEvent_DownloadFinished) _then) = _$AppEvent_DownloadFinishedCopyWithImpl;
@useResult
$Res call({
 PlatformInt64 gameId, String gameName
});




}
/// @nodoc
class _$AppEvent_DownloadFinishedCopyWithImpl<$Res>
    implements $AppEvent_DownloadFinishedCopyWith<$Res> {
  _$AppEvent_DownloadFinishedCopyWithImpl(this._self, this._then);

  final AppEvent_DownloadFinished _self;
  final $Res Function(AppEvent_DownloadFinished) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? gameId = null,Object? gameName = null,}) {
  return _then(AppEvent_DownloadFinished(
gameId: null == gameId ? _self.gameId : gameId // ignore: cast_nullable_to_non_nullable
as PlatformInt64,gameName: null == gameName ? _self.gameName : gameName // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class AppEvent_SyncChanged extends AppEvent {
  const AppEvent_SyncChanged({this.gameId}): super._();
  

 final  PlatformInt64? gameId;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_SyncChangedCopyWith<AppEvent_SyncChanged> get copyWith => _$AppEvent_SyncChangedCopyWithImpl<AppEvent_SyncChanged>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_SyncChanged&&(identical(other.gameId, gameId) || other.gameId == gameId));
}


@override
int get hashCode {
    return Object.hash(runtimeType,gameId);
}

@override
String toString() {
    return 'AppEvent.syncChanged(gameId: $gameId)';
}


}

/// @nodoc
abstract mixin class $AppEvent_SyncChangedCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_SyncChangedCopyWith(AppEvent_SyncChanged value, $Res Function(AppEvent_SyncChanged) _then) = _$AppEvent_SyncChangedCopyWithImpl;
@useResult
$Res call({
 PlatformInt64? gameId
});




}
/// @nodoc
class _$AppEvent_SyncChangedCopyWithImpl<$Res>
    implements $AppEvent_SyncChangedCopyWith<$Res> {
  _$AppEvent_SyncChangedCopyWithImpl(this._self, this._then);

  final AppEvent_SyncChanged _self;
  final $Res Function(AppEvent_SyncChanged) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? gameId = freezed,}) {
  return _then(AppEvent_SyncChanged(
gameId: freezed == gameId ? _self.gameId : gameId // ignore: cast_nullable_to_non_nullable
as PlatformInt64?,
  ));
}


}

/// @nodoc


class AppEvent_ConflictDetected extends AppEvent {
  const AppEvent_ConflictDetected({required this.conflict}): super._();
  

 final  ConflictInfo conflict;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_ConflictDetectedCopyWith<AppEvent_ConflictDetected> get copyWith => _$AppEvent_ConflictDetectedCopyWithImpl<AppEvent_ConflictDetected>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_ConflictDetected&&(identical(other.conflict, conflict) || other.conflict == conflict));
}


@override
int get hashCode {
    return Object.hash(runtimeType,conflict);
}

@override
String toString() {
    return 'AppEvent.conflictDetected(conflict: $conflict)';
}


}

/// @nodoc
abstract mixin class $AppEvent_ConflictDetectedCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_ConflictDetectedCopyWith(AppEvent_ConflictDetected value, $Res Function(AppEvent_ConflictDetected) _then) = _$AppEvent_ConflictDetectedCopyWithImpl;
@useResult
$Res call({
 ConflictInfo conflict
});




}
/// @nodoc
class _$AppEvent_ConflictDetectedCopyWithImpl<$Res>
    implements $AppEvent_ConflictDetectedCopyWith<$Res> {
  _$AppEvent_ConflictDetectedCopyWithImpl(this._self, this._then);

  final AppEvent_ConflictDetected _self;
  final $Res Function(AppEvent_ConflictDetected) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? conflict = null,}) {
  return _then(AppEvent_ConflictDetected(
conflict: null == conflict ? _self.conflict : conflict // ignore: cast_nullable_to_non_nullable
as ConflictInfo,
  ));
}


}

/// @nodoc


class AppEvent_SessionStarted extends AppEvent {
  const AppEvent_SessionStarted({required this.gameId}): super._();
  

 final  PlatformInt64 gameId;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_SessionStartedCopyWith<AppEvent_SessionStarted> get copyWith => _$AppEvent_SessionStartedCopyWithImpl<AppEvent_SessionStarted>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_SessionStarted&&(identical(other.gameId, gameId) || other.gameId == gameId));
}


@override
int get hashCode {
    return Object.hash(runtimeType,gameId);
}

@override
String toString() {
    return 'AppEvent.sessionStarted(gameId: $gameId)';
}


}

/// @nodoc
abstract mixin class $AppEvent_SessionStartedCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_SessionStartedCopyWith(AppEvent_SessionStarted value, $Res Function(AppEvent_SessionStarted) _then) = _$AppEvent_SessionStartedCopyWithImpl;
@useResult
$Res call({
 PlatformInt64 gameId
});




}
/// @nodoc
class _$AppEvent_SessionStartedCopyWithImpl<$Res>
    implements $AppEvent_SessionStartedCopyWith<$Res> {
  _$AppEvent_SessionStartedCopyWithImpl(this._self, this._then);

  final AppEvent_SessionStarted _self;
  final $Res Function(AppEvent_SessionStarted) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? gameId = null,}) {
  return _then(AppEvent_SessionStarted(
gameId: null == gameId ? _self.gameId : gameId // ignore: cast_nullable_to_non_nullable
as PlatformInt64,
  ));
}


}

/// @nodoc


class AppEvent_SessionEnded extends AppEvent {
  const AppEvent_SessionEnded({required this.gameId}): super._();
  

 final  PlatformInt64 gameId;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_SessionEndedCopyWith<AppEvent_SessionEnded> get copyWith => _$AppEvent_SessionEndedCopyWithImpl<AppEvent_SessionEnded>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_SessionEnded&&(identical(other.gameId, gameId) || other.gameId == gameId));
}


@override
int get hashCode {
    return Object.hash(runtimeType,gameId);
}

@override
String toString() {
    return 'AppEvent.sessionEnded(gameId: $gameId)';
}


}

/// @nodoc
abstract mixin class $AppEvent_SessionEndedCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_SessionEndedCopyWith(AppEvent_SessionEnded value, $Res Function(AppEvent_SessionEnded) _then) = _$AppEvent_SessionEndedCopyWithImpl;
@useResult
$Res call({
 PlatformInt64 gameId
});




}
/// @nodoc
class _$AppEvent_SessionEndedCopyWithImpl<$Res>
    implements $AppEvent_SessionEndedCopyWith<$Res> {
  _$AppEvent_SessionEndedCopyWithImpl(this._self, this._then);

  final AppEvent_SessionEnded _self;
  final $Res Function(AppEvent_SessionEnded) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? gameId = null,}) {
  return _then(AppEvent_SessionEnded(
gameId: null == gameId ? _self.gameId : gameId // ignore: cast_nullable_to_non_nullable
as PlatformInt64,
  ));
}


}

/// @nodoc


class AppEvent_Notice extends AppEvent {
  const AppEvent_Notice({required this.level, required this.message}): super._();
  

 final  NoticeLevel level;
 final  String message;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_NoticeCopyWith<AppEvent_Notice> get copyWith => _$AppEvent_NoticeCopyWithImpl<AppEvent_Notice>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_Notice&&(identical(other.level, level) || other.level == level)&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,level,message);
}

@override
String toString() {
    return 'AppEvent.notice(level: $level, message: $message)';
}


}

/// @nodoc
abstract mixin class $AppEvent_NoticeCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_NoticeCopyWith(AppEvent_Notice value, $Res Function(AppEvent_Notice) _then) = _$AppEvent_NoticeCopyWithImpl;
@useResult
$Res call({
 NoticeLevel level, String message
});




}
/// @nodoc
class _$AppEvent_NoticeCopyWithImpl<$Res>
    implements $AppEvent_NoticeCopyWith<$Res> {
  _$AppEvent_NoticeCopyWithImpl(this._self, this._then);

  final AppEvent_Notice _self;
  final $Res Function(AppEvent_Notice) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? level = null,Object? message = null,}) {
  return _then(AppEvent_Notice(
level: null == level ? _self.level : level // ignore: cast_nullable_to_non_nullable
as NoticeLevel,message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class AppEvent_Nav extends AppEvent {
  const AppEvent_Nav({required this.action}): super._();
  

 final  NavAction action;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_NavCopyWith<AppEvent_Nav> get copyWith => _$AppEvent_NavCopyWithImpl<AppEvent_Nav>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_Nav&&(identical(other.action, action) || other.action == action));
}


@override
int get hashCode {
    return Object.hash(runtimeType,action);
}

@override
String toString() {
    return 'AppEvent.nav(action: $action)';
}


}

/// @nodoc
abstract mixin class $AppEvent_NavCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_NavCopyWith(AppEvent_Nav value, $Res Function(AppEvent_Nav) _then) = _$AppEvent_NavCopyWithImpl;
@useResult
$Res call({
 NavAction action
});




}
/// @nodoc
class _$AppEvent_NavCopyWithImpl<$Res>
    implements $AppEvent_NavCopyWith<$Res> {
  _$AppEvent_NavCopyWithImpl(this._self, this._then);

  final AppEvent_Nav _self;
  final $Res Function(AppEvent_Nav) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? action = null,}) {
  return _then(AppEvent_Nav(
action: null == action ? _self.action : action // ignore: cast_nullable_to_non_nullable
as NavAction,
  ));
}


}

/// @nodoc


class AppEvent_DeviceStatusChanged extends AppEvent {
  const AppEvent_DeviceStatusChanged({required this.status}): super._();
  

 final  DeviceStatus status;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_DeviceStatusChangedCopyWith<AppEvent_DeviceStatusChanged> get copyWith => _$AppEvent_DeviceStatusChangedCopyWithImpl<AppEvent_DeviceStatusChanged>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_DeviceStatusChanged&&(identical(other.status, status) || other.status == status));
}


@override
int get hashCode {
    return Object.hash(runtimeType,status);
}

@override
String toString() {
    return 'AppEvent.deviceStatusChanged(status: $status)';
}


}

/// @nodoc
abstract mixin class $AppEvent_DeviceStatusChangedCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_DeviceStatusChangedCopyWith(AppEvent_DeviceStatusChanged value, $Res Function(AppEvent_DeviceStatusChanged) _then) = _$AppEvent_DeviceStatusChangedCopyWithImpl;
@useResult
$Res call({
 DeviceStatus status
});




}
/// @nodoc
class _$AppEvent_DeviceStatusChangedCopyWithImpl<$Res>
    implements $AppEvent_DeviceStatusChangedCopyWith<$Res> {
  _$AppEvent_DeviceStatusChangedCopyWithImpl(this._self, this._then);

  final AppEvent_DeviceStatusChanged _self;
  final $Res Function(AppEvent_DeviceStatusChanged) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? status = null,}) {
  return _then(AppEvent_DeviceStatusChanged(
status: null == status ? _self.status : status // ignore: cast_nullable_to_non_nullable
as DeviceStatus,
  ));
}


}

/// @nodoc


class AppEvent_ControllerChanged extends AppEvent {
  const AppEvent_ControllerChanged({required this.controller}): super._();
  

 final  ControllerStatus controller;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_ControllerChangedCopyWith<AppEvent_ControllerChanged> get copyWith => _$AppEvent_ControllerChangedCopyWithImpl<AppEvent_ControllerChanged>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_ControllerChanged&&(identical(other.controller, controller) || other.controller == controller));
}


@override
int get hashCode {
    return Object.hash(runtimeType,controller);
}

@override
String toString() {
    return 'AppEvent.controllerChanged(controller: $controller)';
}


}

/// @nodoc
abstract mixin class $AppEvent_ControllerChangedCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_ControllerChangedCopyWith(AppEvent_ControllerChanged value, $Res Function(AppEvent_ControllerChanged) _then) = _$AppEvent_ControllerChangedCopyWithImpl;
@useResult
$Res call({
 ControllerStatus controller
});




}
/// @nodoc
class _$AppEvent_ControllerChangedCopyWithImpl<$Res>
    implements $AppEvent_ControllerChangedCopyWith<$Res> {
  _$AppEvent_ControllerChangedCopyWithImpl(this._self, this._then);

  final AppEvent_ControllerChanged _self;
  final $Res Function(AppEvent_ControllerChanged) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? controller = null,}) {
  return _then(AppEvent_ControllerChanged(
controller: null == controller ? _self.controller : controller // ignore: cast_nullable_to_non_nullable
as ControllerStatus,
  ));
}


}

/// @nodoc
mixin _$InstallStatus {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is InstallStatus);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'InstallStatus()';
}


}

/// @nodoc
class $InstallStatusCopyWith<$Res>  {
$InstallStatusCopyWith(InstallStatus _, $Res Function(InstallStatus) __);
}


/// Adds pattern-matching-related methods to [InstallStatus].
extension InstallStatusPatterns on InstallStatus {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( InstallStatus_NotInstalled value)?  notInstalled,TResult Function( InstallStatus_Queued value)?  queued,TResult Function( InstallStatus_Downloading value)?  downloading,TResult Function( InstallStatus_Paused value)?  paused,TResult Function( InstallStatus_Installed value)?  installed,TResult Function( InstallStatus_Failed value)?  failed,TResult Function( InstallStatus_Missing value)?  missing,TResult Function( InstallStatus_Orphaned value)?  orphaned,required TResult orElse(),}){
final _that = this;
switch (_that) {
case InstallStatus_NotInstalled() when notInstalled != null:
return notInstalled(_that);case InstallStatus_Queued() when queued != null:
return queued(_that);case InstallStatus_Downloading() when downloading != null:
return downloading(_that);case InstallStatus_Paused() when paused != null:
return paused(_that);case InstallStatus_Installed() when installed != null:
return installed(_that);case InstallStatus_Failed() when failed != null:
return failed(_that);case InstallStatus_Missing() when missing != null:
return missing(_that);case InstallStatus_Orphaned() when orphaned != null:
return orphaned(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( InstallStatus_NotInstalled value)  notInstalled,required TResult Function( InstallStatus_Queued value)  queued,required TResult Function( InstallStatus_Downloading value)  downloading,required TResult Function( InstallStatus_Paused value)  paused,required TResult Function( InstallStatus_Installed value)  installed,required TResult Function( InstallStatus_Failed value)  failed,required TResult Function( InstallStatus_Missing value)  missing,required TResult Function( InstallStatus_Orphaned value)  orphaned,}){
final _that = this;
switch (_that) {
case InstallStatus_NotInstalled():
return notInstalled(_that);case InstallStatus_Queued():
return queued(_that);case InstallStatus_Downloading():
return downloading(_that);case InstallStatus_Paused():
return paused(_that);case InstallStatus_Installed():
return installed(_that);case InstallStatus_Failed():
return failed(_that);case InstallStatus_Missing():
return missing(_that);case InstallStatus_Orphaned():
return orphaned(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( InstallStatus_NotInstalled value)?  notInstalled,TResult? Function( InstallStatus_Queued value)?  queued,TResult? Function( InstallStatus_Downloading value)?  downloading,TResult? Function( InstallStatus_Paused value)?  paused,TResult? Function( InstallStatus_Installed value)?  installed,TResult? Function( InstallStatus_Failed value)?  failed,TResult? Function( InstallStatus_Missing value)?  missing,TResult? Function( InstallStatus_Orphaned value)?  orphaned,}){
final _that = this;
switch (_that) {
case InstallStatus_NotInstalled() when notInstalled != null:
return notInstalled(_that);case InstallStatus_Queued() when queued != null:
return queued(_that);case InstallStatus_Downloading() when downloading != null:
return downloading(_that);case InstallStatus_Paused() when paused != null:
return paused(_that);case InstallStatus_Installed() when installed != null:
return installed(_that);case InstallStatus_Failed() when failed != null:
return failed(_that);case InstallStatus_Missing() when missing != null:
return missing(_that);case InstallStatus_Orphaned() when orphaned != null:
return orphaned(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  notInstalled,TResult Function()?  queued,TResult Function( double progress)?  downloading,TResult Function( double progress)?  paused,TResult Function()?  installed,TResult Function( String message)?  failed,TResult Function()?  missing,TResult Function()?  orphaned,required TResult orElse(),}) {final _that = this;
switch (_that) {
case InstallStatus_NotInstalled() when notInstalled != null:
return notInstalled();case InstallStatus_Queued() when queued != null:
return queued();case InstallStatus_Downloading() when downloading != null:
return downloading(_that.progress);case InstallStatus_Paused() when paused != null:
return paused(_that.progress);case InstallStatus_Installed() when installed != null:
return installed();case InstallStatus_Failed() when failed != null:
return failed(_that.message);case InstallStatus_Missing() when missing != null:
return missing();case InstallStatus_Orphaned() when orphaned != null:
return orphaned();case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  notInstalled,required TResult Function()  queued,required TResult Function( double progress)  downloading,required TResult Function( double progress)  paused,required TResult Function()  installed,required TResult Function( String message)  failed,required TResult Function()  missing,required TResult Function()  orphaned,}) {final _that = this;
switch (_that) {
case InstallStatus_NotInstalled():
return notInstalled();case InstallStatus_Queued():
return queued();case InstallStatus_Downloading():
return downloading(_that.progress);case InstallStatus_Paused():
return paused(_that.progress);case InstallStatus_Installed():
return installed();case InstallStatus_Failed():
return failed(_that.message);case InstallStatus_Missing():
return missing();case InstallStatus_Orphaned():
return orphaned();}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  notInstalled,TResult? Function()?  queued,TResult? Function( double progress)?  downloading,TResult? Function( double progress)?  paused,TResult? Function()?  installed,TResult? Function( String message)?  failed,TResult? Function()?  missing,TResult? Function()?  orphaned,}) {final _that = this;
switch (_that) {
case InstallStatus_NotInstalled() when notInstalled != null:
return notInstalled();case InstallStatus_Queued() when queued != null:
return queued();case InstallStatus_Downloading() when downloading != null:
return downloading(_that.progress);case InstallStatus_Paused() when paused != null:
return paused(_that.progress);case InstallStatus_Installed() when installed != null:
return installed();case InstallStatus_Failed() when failed != null:
return failed(_that.message);case InstallStatus_Missing() when missing != null:
return missing();case InstallStatus_Orphaned() when orphaned != null:
return orphaned();case _:
  return null;

}
}

}

/// @nodoc


class InstallStatus_NotInstalled extends InstallStatus {
  const InstallStatus_NotInstalled(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is InstallStatus_NotInstalled);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'InstallStatus.notInstalled()';
}


}




/// @nodoc


class InstallStatus_Queued extends InstallStatus {
  const InstallStatus_Queued(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is InstallStatus_Queued);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'InstallStatus.queued()';
}


}




/// @nodoc


class InstallStatus_Downloading extends InstallStatus {
  const InstallStatus_Downloading({required this.progress}): super._();
  

 final  double progress;

/// Create a copy of InstallStatus
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$InstallStatus_DownloadingCopyWith<InstallStatus_Downloading> get copyWith => _$InstallStatus_DownloadingCopyWithImpl<InstallStatus_Downloading>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is InstallStatus_Downloading&&(identical(other.progress, progress) || other.progress == progress));
}


@override
int get hashCode {
    return Object.hash(runtimeType,progress);
}

@override
String toString() {
    return 'InstallStatus.downloading(progress: $progress)';
}


}

/// @nodoc
abstract mixin class $InstallStatus_DownloadingCopyWith<$Res> implements $InstallStatusCopyWith<$Res> {
  factory $InstallStatus_DownloadingCopyWith(InstallStatus_Downloading value, $Res Function(InstallStatus_Downloading) _then) = _$InstallStatus_DownloadingCopyWithImpl;
@useResult
$Res call({
 double progress
});




}
/// @nodoc
class _$InstallStatus_DownloadingCopyWithImpl<$Res>
    implements $InstallStatus_DownloadingCopyWith<$Res> {
  _$InstallStatus_DownloadingCopyWithImpl(this._self, this._then);

  final InstallStatus_Downloading _self;
  final $Res Function(InstallStatus_Downloading) _then;

/// Create a copy of InstallStatus
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? progress = null,}) {
  return _then(InstallStatus_Downloading(
progress: null == progress ? _self.progress : progress // ignore: cast_nullable_to_non_nullable
as double,
  ));
}


}

/// @nodoc


class InstallStatus_Paused extends InstallStatus {
  const InstallStatus_Paused({required this.progress}): super._();
  

 final  double progress;

/// Create a copy of InstallStatus
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$InstallStatus_PausedCopyWith<InstallStatus_Paused> get copyWith => _$InstallStatus_PausedCopyWithImpl<InstallStatus_Paused>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is InstallStatus_Paused&&(identical(other.progress, progress) || other.progress == progress));
}


@override
int get hashCode {
    return Object.hash(runtimeType,progress);
}

@override
String toString() {
    return 'InstallStatus.paused(progress: $progress)';
}


}

/// @nodoc
abstract mixin class $InstallStatus_PausedCopyWith<$Res> implements $InstallStatusCopyWith<$Res> {
  factory $InstallStatus_PausedCopyWith(InstallStatus_Paused value, $Res Function(InstallStatus_Paused) _then) = _$InstallStatus_PausedCopyWithImpl;
@useResult
$Res call({
 double progress
});




}
/// @nodoc
class _$InstallStatus_PausedCopyWithImpl<$Res>
    implements $InstallStatus_PausedCopyWith<$Res> {
  _$InstallStatus_PausedCopyWithImpl(this._self, this._then);

  final InstallStatus_Paused _self;
  final $Res Function(InstallStatus_Paused) _then;

/// Create a copy of InstallStatus
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? progress = null,}) {
  return _then(InstallStatus_Paused(
progress: null == progress ? _self.progress : progress // ignore: cast_nullable_to_non_nullable
as double,
  ));
}


}

/// @nodoc


class InstallStatus_Installed extends InstallStatus {
  const InstallStatus_Installed(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is InstallStatus_Installed);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'InstallStatus.installed()';
}


}




/// @nodoc


class InstallStatus_Failed extends InstallStatus {
  const InstallStatus_Failed({required this.message}): super._();
  

 final  String message;

/// Create a copy of InstallStatus
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$InstallStatus_FailedCopyWith<InstallStatus_Failed> get copyWith => _$InstallStatus_FailedCopyWithImpl<InstallStatus_Failed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is InstallStatus_Failed&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,message);
}

@override
String toString() {
    return 'InstallStatus.failed(message: $message)';
}


}

/// @nodoc
abstract mixin class $InstallStatus_FailedCopyWith<$Res> implements $InstallStatusCopyWith<$Res> {
  factory $InstallStatus_FailedCopyWith(InstallStatus_Failed value, $Res Function(InstallStatus_Failed) _then) = _$InstallStatus_FailedCopyWithImpl;
@useResult
$Res call({
 String message
});




}
/// @nodoc
class _$InstallStatus_FailedCopyWithImpl<$Res>
    implements $InstallStatus_FailedCopyWith<$Res> {
  _$InstallStatus_FailedCopyWithImpl(this._self, this._then);

  final InstallStatus_Failed _self;
  final $Res Function(InstallStatus_Failed) _then;

/// Create a copy of InstallStatus
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? message = null,}) {
  return _then(InstallStatus_Failed(
message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class InstallStatus_Missing extends InstallStatus {
  const InstallStatus_Missing(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is InstallStatus_Missing);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'InstallStatus.missing()';
}


}




/// @nodoc


class InstallStatus_Orphaned extends InstallStatus {
  const InstallStatus_Orphaned(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is InstallStatus_Orphaned);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'InstallStatus.orphaned()';
}


}




/// @nodoc
mixin _$PairState {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PairState);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PairState()';
}


}

/// @nodoc
class $PairStateCopyWith<$Res>  {
$PairStateCopyWith(PairState _, $Res Function(PairState) __);
}


/// Adds pattern-matching-related methods to [PairState].
extension PairStatePatterns on PairState {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( PairState_Pending value)?  pending,TResult Function( PairState_Approved value)?  approved,TResult Function( PairState_Denied value)?  denied,TResult Function( PairState_Expired value)?  expired,TResult Function( PairState_Failed value)?  failed,TResult Function( PairState_Cancelled value)?  cancelled,required TResult orElse(),}){
final _that = this;
switch (_that) {
case PairState_Pending() when pending != null:
return pending(_that);case PairState_Approved() when approved != null:
return approved(_that);case PairState_Denied() when denied != null:
return denied(_that);case PairState_Expired() when expired != null:
return expired(_that);case PairState_Failed() when failed != null:
return failed(_that);case PairState_Cancelled() when cancelled != null:
return cancelled(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( PairState_Pending value)  pending,required TResult Function( PairState_Approved value)  approved,required TResult Function( PairState_Denied value)  denied,required TResult Function( PairState_Expired value)  expired,required TResult Function( PairState_Failed value)  failed,required TResult Function( PairState_Cancelled value)  cancelled,}){
final _that = this;
switch (_that) {
case PairState_Pending():
return pending(_that);case PairState_Approved():
return approved(_that);case PairState_Denied():
return denied(_that);case PairState_Expired():
return expired(_that);case PairState_Failed():
return failed(_that);case PairState_Cancelled():
return cancelled(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( PairState_Pending value)?  pending,TResult? Function( PairState_Approved value)?  approved,TResult? Function( PairState_Denied value)?  denied,TResult? Function( PairState_Expired value)?  expired,TResult? Function( PairState_Failed value)?  failed,TResult? Function( PairState_Cancelled value)?  cancelled,}){
final _that = this;
switch (_that) {
case PairState_Pending() when pending != null:
return pending(_that);case PairState_Approved() when approved != null:
return approved(_that);case PairState_Denied() when denied != null:
return denied(_that);case PairState_Expired() when expired != null:
return expired(_that);case PairState_Failed() when failed != null:
return failed(_that);case PairState_Cancelled() when cancelled != null:
return cancelled(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  pending,TResult Function( String username)?  approved,TResult Function()?  denied,TResult Function()?  expired,TResult Function( String message)?  failed,TResult Function()?  cancelled,required TResult orElse(),}) {final _that = this;
switch (_that) {
case PairState_Pending() when pending != null:
return pending();case PairState_Approved() when approved != null:
return approved(_that.username);case PairState_Denied() when denied != null:
return denied();case PairState_Expired() when expired != null:
return expired();case PairState_Failed() when failed != null:
return failed(_that.message);case PairState_Cancelled() when cancelled != null:
return cancelled();case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  pending,required TResult Function( String username)  approved,required TResult Function()  denied,required TResult Function()  expired,required TResult Function( String message)  failed,required TResult Function()  cancelled,}) {final _that = this;
switch (_that) {
case PairState_Pending():
return pending();case PairState_Approved():
return approved(_that.username);case PairState_Denied():
return denied();case PairState_Expired():
return expired();case PairState_Failed():
return failed(_that.message);case PairState_Cancelled():
return cancelled();}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  pending,TResult? Function( String username)?  approved,TResult? Function()?  denied,TResult? Function()?  expired,TResult? Function( String message)?  failed,TResult? Function()?  cancelled,}) {final _that = this;
switch (_that) {
case PairState_Pending() when pending != null:
return pending();case PairState_Approved() when approved != null:
return approved(_that.username);case PairState_Denied() when denied != null:
return denied();case PairState_Expired() when expired != null:
return expired();case PairState_Failed() when failed != null:
return failed(_that.message);case PairState_Cancelled() when cancelled != null:
return cancelled();case _:
  return null;

}
}

}

/// @nodoc


class PairState_Pending extends PairState {
  const PairState_Pending(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PairState_Pending);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PairState.pending()';
}


}




/// @nodoc


class PairState_Approved extends PairState {
  const PairState_Approved({required this.username}): super._();
  

 final  String username;

/// Create a copy of PairState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PairState_ApprovedCopyWith<PairState_Approved> get copyWith => _$PairState_ApprovedCopyWithImpl<PairState_Approved>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PairState_Approved&&(identical(other.username, username) || other.username == username));
}


@override
int get hashCode {
    return Object.hash(runtimeType,username);
}

@override
String toString() {
    return 'PairState.approved(username: $username)';
}


}

/// @nodoc
abstract mixin class $PairState_ApprovedCopyWith<$Res> implements $PairStateCopyWith<$Res> {
  factory $PairState_ApprovedCopyWith(PairState_Approved value, $Res Function(PairState_Approved) _then) = _$PairState_ApprovedCopyWithImpl;
@useResult
$Res call({
 String username
});




}
/// @nodoc
class _$PairState_ApprovedCopyWithImpl<$Res>
    implements $PairState_ApprovedCopyWith<$Res> {
  _$PairState_ApprovedCopyWithImpl(this._self, this._then);

  final PairState_Approved _self;
  final $Res Function(PairState_Approved) _then;

/// Create a copy of PairState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? username = null,}) {
  return _then(PairState_Approved(
username: null == username ? _self.username : username // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class PairState_Denied extends PairState {
  const PairState_Denied(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PairState_Denied);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PairState.denied()';
}


}




/// @nodoc


class PairState_Expired extends PairState {
  const PairState_Expired(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PairState_Expired);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PairState.expired()';
}


}




/// @nodoc


class PairState_Failed extends PairState {
  const PairState_Failed({required this.message}): super._();
  

 final  String message;

/// Create a copy of PairState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PairState_FailedCopyWith<PairState_Failed> get copyWith => _$PairState_FailedCopyWithImpl<PairState_Failed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PairState_Failed&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,message);
}

@override
String toString() {
    return 'PairState.failed(message: $message)';
}


}

/// @nodoc
abstract mixin class $PairState_FailedCopyWith<$Res> implements $PairStateCopyWith<$Res> {
  factory $PairState_FailedCopyWith(PairState_Failed value, $Res Function(PairState_Failed) _then) = _$PairState_FailedCopyWithImpl;
@useResult
$Res call({
 String message
});




}
/// @nodoc
class _$PairState_FailedCopyWithImpl<$Res>
    implements $PairState_FailedCopyWith<$Res> {
  _$PairState_FailedCopyWithImpl(this._self, this._then);

  final PairState_Failed _self;
  final $Res Function(PairState_Failed) _then;

/// Create a copy of PairState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? message = null,}) {
  return _then(PairState_Failed(
message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class PairState_Cancelled extends PairState {
  const PairState_Cancelled(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PairState_Cancelled);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PairState.cancelled()';
}


}




/// @nodoc
mixin _$PlayOutcome {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayOutcome);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PlayOutcome()';
}


}

/// @nodoc
class $PlayOutcomeCopyWith<$Res>  {
$PlayOutcomeCopyWith(PlayOutcome _, $Res Function(PlayOutcome) __);
}


/// Adds pattern-matching-related methods to [PlayOutcome].
extension PlayOutcomePatterns on PlayOutcome {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( PlayOutcome_Launched value)?  launched,TResult Function( PlayOutcome_NeedsDownload value)?  needsDownload,TResult Function( PlayOutcome_NeedsEmulator value)?  needsEmulator,TResult Function( PlayOutcome_Conflict value)?  conflict,TResult Function( PlayOutcome_Error value)?  error,required TResult orElse(),}){
final _that = this;
switch (_that) {
case PlayOutcome_Launched() when launched != null:
return launched(_that);case PlayOutcome_NeedsDownload() when needsDownload != null:
return needsDownload(_that);case PlayOutcome_NeedsEmulator() when needsEmulator != null:
return needsEmulator(_that);case PlayOutcome_Conflict() when conflict != null:
return conflict(_that);case PlayOutcome_Error() when error != null:
return error(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( PlayOutcome_Launched value)  launched,required TResult Function( PlayOutcome_NeedsDownload value)  needsDownload,required TResult Function( PlayOutcome_NeedsEmulator value)  needsEmulator,required TResult Function( PlayOutcome_Conflict value)  conflict,required TResult Function( PlayOutcome_Error value)  error,}){
final _that = this;
switch (_that) {
case PlayOutcome_Launched():
return launched(_that);case PlayOutcome_NeedsDownload():
return needsDownload(_that);case PlayOutcome_NeedsEmulator():
return needsEmulator(_that);case PlayOutcome_Conflict():
return conflict(_that);case PlayOutcome_Error():
return error(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( PlayOutcome_Launched value)?  launched,TResult? Function( PlayOutcome_NeedsDownload value)?  needsDownload,TResult? Function( PlayOutcome_NeedsEmulator value)?  needsEmulator,TResult? Function( PlayOutcome_Conflict value)?  conflict,TResult? Function( PlayOutcome_Error value)?  error,}){
final _that = this;
switch (_that) {
case PlayOutcome_Launched() when launched != null:
return launched(_that);case PlayOutcome_NeedsDownload() when needsDownload != null:
return needsDownload(_that);case PlayOutcome_NeedsEmulator() when needsEmulator != null:
return needsEmulator(_that);case PlayOutcome_Conflict() when conflict != null:
return conflict(_that);case PlayOutcome_Error() when error != null:
return error(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  launched,TResult Function()?  needsDownload,TResult Function( String platformName)?  needsEmulator,TResult Function( ConflictInfo conflict)?  conflict,TResult Function( String message)?  error,required TResult orElse(),}) {final _that = this;
switch (_that) {
case PlayOutcome_Launched() when launched != null:
return launched();case PlayOutcome_NeedsDownload() when needsDownload != null:
return needsDownload();case PlayOutcome_NeedsEmulator() when needsEmulator != null:
return needsEmulator(_that.platformName);case PlayOutcome_Conflict() when conflict != null:
return conflict(_that.conflict);case PlayOutcome_Error() when error != null:
return error(_that.message);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  launched,required TResult Function()  needsDownload,required TResult Function( String platformName)  needsEmulator,required TResult Function( ConflictInfo conflict)  conflict,required TResult Function( String message)  error,}) {final _that = this;
switch (_that) {
case PlayOutcome_Launched():
return launched();case PlayOutcome_NeedsDownload():
return needsDownload();case PlayOutcome_NeedsEmulator():
return needsEmulator(_that.platformName);case PlayOutcome_Conflict():
return conflict(_that.conflict);case PlayOutcome_Error():
return error(_that.message);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  launched,TResult? Function()?  needsDownload,TResult? Function( String platformName)?  needsEmulator,TResult? Function( ConflictInfo conflict)?  conflict,TResult? Function( String message)?  error,}) {final _that = this;
switch (_that) {
case PlayOutcome_Launched() when launched != null:
return launched();case PlayOutcome_NeedsDownload() when needsDownload != null:
return needsDownload();case PlayOutcome_NeedsEmulator() when needsEmulator != null:
return needsEmulator(_that.platformName);case PlayOutcome_Conflict() when conflict != null:
return conflict(_that.conflict);case PlayOutcome_Error() when error != null:
return error(_that.message);case _:
  return null;

}
}

}

/// @nodoc


class PlayOutcome_Launched extends PlayOutcome {
  const PlayOutcome_Launched(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayOutcome_Launched);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PlayOutcome.launched()';
}


}




/// @nodoc


class PlayOutcome_NeedsDownload extends PlayOutcome {
  const PlayOutcome_NeedsDownload(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayOutcome_NeedsDownload);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PlayOutcome.needsDownload()';
}


}




/// @nodoc


class PlayOutcome_NeedsEmulator extends PlayOutcome {
  const PlayOutcome_NeedsEmulator({required this.platformName}): super._();
  

 final  String platformName;

/// Create a copy of PlayOutcome
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PlayOutcome_NeedsEmulatorCopyWith<PlayOutcome_NeedsEmulator> get copyWith => _$PlayOutcome_NeedsEmulatorCopyWithImpl<PlayOutcome_NeedsEmulator>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayOutcome_NeedsEmulator&&(identical(other.platformName, platformName) || other.platformName == platformName));
}


@override
int get hashCode {
    return Object.hash(runtimeType,platformName);
}

@override
String toString() {
    return 'PlayOutcome.needsEmulator(platformName: $platformName)';
}


}

/// @nodoc
abstract mixin class $PlayOutcome_NeedsEmulatorCopyWith<$Res> implements $PlayOutcomeCopyWith<$Res> {
  factory $PlayOutcome_NeedsEmulatorCopyWith(PlayOutcome_NeedsEmulator value, $Res Function(PlayOutcome_NeedsEmulator) _then) = _$PlayOutcome_NeedsEmulatorCopyWithImpl;
@useResult
$Res call({
 String platformName
});




}
/// @nodoc
class _$PlayOutcome_NeedsEmulatorCopyWithImpl<$Res>
    implements $PlayOutcome_NeedsEmulatorCopyWith<$Res> {
  _$PlayOutcome_NeedsEmulatorCopyWithImpl(this._self, this._then);

  final PlayOutcome_NeedsEmulator _self;
  final $Res Function(PlayOutcome_NeedsEmulator) _then;

/// Create a copy of PlayOutcome
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? platformName = null,}) {
  return _then(PlayOutcome_NeedsEmulator(
platformName: null == platformName ? _self.platformName : platformName // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class PlayOutcome_Conflict extends PlayOutcome {
  const PlayOutcome_Conflict({required this.conflict}): super._();
  

 final  ConflictInfo conflict;

/// Create a copy of PlayOutcome
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PlayOutcome_ConflictCopyWith<PlayOutcome_Conflict> get copyWith => _$PlayOutcome_ConflictCopyWithImpl<PlayOutcome_Conflict>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayOutcome_Conflict&&(identical(other.conflict, conflict) || other.conflict == conflict));
}


@override
int get hashCode {
    return Object.hash(runtimeType,conflict);
}

@override
String toString() {
    return 'PlayOutcome.conflict(conflict: $conflict)';
}


}

/// @nodoc
abstract mixin class $PlayOutcome_ConflictCopyWith<$Res> implements $PlayOutcomeCopyWith<$Res> {
  factory $PlayOutcome_ConflictCopyWith(PlayOutcome_Conflict value, $Res Function(PlayOutcome_Conflict) _then) = _$PlayOutcome_ConflictCopyWithImpl;
@useResult
$Res call({
 ConflictInfo conflict
});




}
/// @nodoc
class _$PlayOutcome_ConflictCopyWithImpl<$Res>
    implements $PlayOutcome_ConflictCopyWith<$Res> {
  _$PlayOutcome_ConflictCopyWithImpl(this._self, this._then);

  final PlayOutcome_Conflict _self;
  final $Res Function(PlayOutcome_Conflict) _then;

/// Create a copy of PlayOutcome
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? conflict = null,}) {
  return _then(PlayOutcome_Conflict(
conflict: null == conflict ? _self.conflict : conflict // ignore: cast_nullable_to_non_nullable
as ConflictInfo,
  ));
}


}

/// @nodoc


class PlayOutcome_Error extends PlayOutcome {
  const PlayOutcome_Error({required this.message}): super._();
  

 final  String message;

/// Create a copy of PlayOutcome
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PlayOutcome_ErrorCopyWith<PlayOutcome_Error> get copyWith => _$PlayOutcome_ErrorCopyWithImpl<PlayOutcome_Error>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayOutcome_Error&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,message);
}

@override
String toString() {
    return 'PlayOutcome.error(message: $message)';
}


}

/// @nodoc
abstract mixin class $PlayOutcome_ErrorCopyWith<$Res> implements $PlayOutcomeCopyWith<$Res> {
  factory $PlayOutcome_ErrorCopyWith(PlayOutcome_Error value, $Res Function(PlayOutcome_Error) _then) = _$PlayOutcome_ErrorCopyWithImpl;
@useResult
$Res call({
 String message
});




}
/// @nodoc
class _$PlayOutcome_ErrorCopyWithImpl<$Res>
    implements $PlayOutcome_ErrorCopyWith<$Res> {
  _$PlayOutcome_ErrorCopyWithImpl(this._self, this._then);

  final PlayOutcome_Error _self;
  final $Res Function(PlayOutcome_Error) _then;

/// Create a copy of PlayOutcome
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? message = null,}) {
  return _then(PlayOutcome_Error(
message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on

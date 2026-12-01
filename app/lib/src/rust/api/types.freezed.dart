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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  libraryChanged,TResult Function( AppStatus status)?  statusChanged,TResult Function( PlatformInt64 gameId,  BigInt received,  BigInt total,  BigInt? bytesPerSec,  BigInt? etaSecs)?  downloadProgress,TResult Function( PlatformInt64 gameId)?  installChanged,TResult Function( PlatformInt64 gameId,  String gameName)?  downloadFinished,TResult Function( PlatformInt64? gameId)?  syncChanged,TResult Function( ConflictInfo conflict)?  conflictDetected,TResult Function( PlatformInt64 gameId)?  sessionStarted,TResult Function( PlatformInt64 gameId)?  sessionEnded,TResult Function( NoticeLevel level,  Notice notice)?  notice,TResult Function( NavAction action)?  nav,TResult Function( DeviceStatus status)?  deviceStatusChanged,TResult Function( ControllerStatus controller)?  controllerChanged,required TResult orElse(),}) {final _that = this;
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
return notice(_that.level,_that.notice);case AppEvent_Nav() when nav != null:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  libraryChanged,required TResult Function( AppStatus status)  statusChanged,required TResult Function( PlatformInt64 gameId,  BigInt received,  BigInt total,  BigInt? bytesPerSec,  BigInt? etaSecs)  downloadProgress,required TResult Function( PlatformInt64 gameId)  installChanged,required TResult Function( PlatformInt64 gameId,  String gameName)  downloadFinished,required TResult Function( PlatformInt64? gameId)  syncChanged,required TResult Function( ConflictInfo conflict)  conflictDetected,required TResult Function( PlatformInt64 gameId)  sessionStarted,required TResult Function( PlatformInt64 gameId)  sessionEnded,required TResult Function( NoticeLevel level,  Notice notice)  notice,required TResult Function( NavAction action)  nav,required TResult Function( DeviceStatus status)  deviceStatusChanged,required TResult Function( ControllerStatus controller)  controllerChanged,}) {final _that = this;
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
return notice(_that.level,_that.notice);case AppEvent_Nav():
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  libraryChanged,TResult? Function( AppStatus status)?  statusChanged,TResult? Function( PlatformInt64 gameId,  BigInt received,  BigInt total,  BigInt? bytesPerSec,  BigInt? etaSecs)?  downloadProgress,TResult? Function( PlatformInt64 gameId)?  installChanged,TResult? Function( PlatformInt64 gameId,  String gameName)?  downloadFinished,TResult? Function( PlatformInt64? gameId)?  syncChanged,TResult? Function( ConflictInfo conflict)?  conflictDetected,TResult? Function( PlatformInt64 gameId)?  sessionStarted,TResult? Function( PlatformInt64 gameId)?  sessionEnded,TResult? Function( NoticeLevel level,  Notice notice)?  notice,TResult? Function( NavAction action)?  nav,TResult? Function( DeviceStatus status)?  deviceStatusChanged,TResult? Function( ControllerStatus controller)?  controllerChanged,}) {final _that = this;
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
return notice(_that.level,_that.notice);case AppEvent_Nav() when nav != null:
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
  const AppEvent_Notice({required this.level, required this.notice}): super._();
  

 final  NoticeLevel level;
 final  Notice notice;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppEvent_NoticeCopyWith<AppEvent_Notice> get copyWith => _$AppEvent_NoticeCopyWithImpl<AppEvent_Notice>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is AppEvent_Notice&&(identical(other.level, level) || other.level == level)&&(identical(other.notice, notice) || other.notice == notice));
}


@override
int get hashCode {
    return Object.hash(runtimeType,level,notice);
}

@override
String toString() {
    return 'AppEvent.notice(level: $level, notice: $notice)';
}


}

/// @nodoc
abstract mixin class $AppEvent_NoticeCopyWith<$Res> implements $AppEventCopyWith<$Res> {
  factory $AppEvent_NoticeCopyWith(AppEvent_Notice value, $Res Function(AppEvent_Notice) _then) = _$AppEvent_NoticeCopyWithImpl;
@useResult
$Res call({
 NoticeLevel level, Notice notice
});


$NoticeCopyWith<$Res> get notice;

}
/// @nodoc
class _$AppEvent_NoticeCopyWithImpl<$Res>
    implements $AppEvent_NoticeCopyWith<$Res> {
  _$AppEvent_NoticeCopyWithImpl(this._self, this._then);

  final AppEvent_Notice _self;
  final $Res Function(AppEvent_Notice) _then;

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? level = null,Object? notice = null,}) {
  return _then(AppEvent_Notice(
level: null == level ? _self.level : level // ignore: cast_nullable_to_non_nullable
as NoticeLevel,notice: null == notice ? _self.notice : notice // ignore: cast_nullable_to_non_nullable
as Notice,
  ));
}

/// Create a copy of AppEvent
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$NoticeCopyWith<$Res> get notice {
  
  return $NoticeCopyWith<$Res>(_self.notice, (value) {
    return _then(_self.copyWith(notice: value));
  });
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
mixin _$DownloadFailure {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'DownloadFailure()';
}


}

/// @nodoc
class $DownloadFailureCopyWith<$Res>  {
$DownloadFailureCopyWith(DownloadFailure _, $Res Function(DownloadFailure) __);
}


/// Adds pattern-matching-related methods to [DownloadFailure].
extension DownloadFailurePatterns on DownloadFailure {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( DownloadFailure_Offline value)?  offline,TResult Function( DownloadFailure_Server value)?  server,TResult Function( DownloadFailure_NotOnServer value)?  notOnServer,TResult Function( DownloadFailure_SignInRefused value)?  signInRefused,TResult Function( DownloadFailure_DiskFull value)?  diskFull,TResult Function( DownloadFailure_NotEnoughSpace value)?  notEnoughSpace,TResult Function( DownloadFailure_WriteFailed value)?  writeFailed,TResult Function( DownloadFailure_Checksum value)?  checksum,TResult Function( DownloadFailure_ExtractFailed value)?  extractFailed,TResult Function( DownloadFailure_ChangedOnServer value)?  changedOnServer,TResult Function( DownloadFailure_Interrupted value)?  interrupted,TResult Function( DownloadFailure_Other value)?  other,required TResult orElse(),}){
final _that = this;
switch (_that) {
case DownloadFailure_Offline() when offline != null:
return offline(_that);case DownloadFailure_Server() when server != null:
return server(_that);case DownloadFailure_NotOnServer() when notOnServer != null:
return notOnServer(_that);case DownloadFailure_SignInRefused() when signInRefused != null:
return signInRefused(_that);case DownloadFailure_DiskFull() when diskFull != null:
return diskFull(_that);case DownloadFailure_NotEnoughSpace() when notEnoughSpace != null:
return notEnoughSpace(_that);case DownloadFailure_WriteFailed() when writeFailed != null:
return writeFailed(_that);case DownloadFailure_Checksum() when checksum != null:
return checksum(_that);case DownloadFailure_ExtractFailed() when extractFailed != null:
return extractFailed(_that);case DownloadFailure_ChangedOnServer() when changedOnServer != null:
return changedOnServer(_that);case DownloadFailure_Interrupted() when interrupted != null:
return interrupted(_that);case DownloadFailure_Other() when other != null:
return other(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( DownloadFailure_Offline value)  offline,required TResult Function( DownloadFailure_Server value)  server,required TResult Function( DownloadFailure_NotOnServer value)  notOnServer,required TResult Function( DownloadFailure_SignInRefused value)  signInRefused,required TResult Function( DownloadFailure_DiskFull value)  diskFull,required TResult Function( DownloadFailure_NotEnoughSpace value)  notEnoughSpace,required TResult Function( DownloadFailure_WriteFailed value)  writeFailed,required TResult Function( DownloadFailure_Checksum value)  checksum,required TResult Function( DownloadFailure_ExtractFailed value)  extractFailed,required TResult Function( DownloadFailure_ChangedOnServer value)  changedOnServer,required TResult Function( DownloadFailure_Interrupted value)  interrupted,required TResult Function( DownloadFailure_Other value)  other,}){
final _that = this;
switch (_that) {
case DownloadFailure_Offline():
return offline(_that);case DownloadFailure_Server():
return server(_that);case DownloadFailure_NotOnServer():
return notOnServer(_that);case DownloadFailure_SignInRefused():
return signInRefused(_that);case DownloadFailure_DiskFull():
return diskFull(_that);case DownloadFailure_NotEnoughSpace():
return notEnoughSpace(_that);case DownloadFailure_WriteFailed():
return writeFailed(_that);case DownloadFailure_Checksum():
return checksum(_that);case DownloadFailure_ExtractFailed():
return extractFailed(_that);case DownloadFailure_ChangedOnServer():
return changedOnServer(_that);case DownloadFailure_Interrupted():
return interrupted(_that);case DownloadFailure_Other():
return other(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( DownloadFailure_Offline value)?  offline,TResult? Function( DownloadFailure_Server value)?  server,TResult? Function( DownloadFailure_NotOnServer value)?  notOnServer,TResult? Function( DownloadFailure_SignInRefused value)?  signInRefused,TResult? Function( DownloadFailure_DiskFull value)?  diskFull,TResult? Function( DownloadFailure_NotEnoughSpace value)?  notEnoughSpace,TResult? Function( DownloadFailure_WriteFailed value)?  writeFailed,TResult? Function( DownloadFailure_Checksum value)?  checksum,TResult? Function( DownloadFailure_ExtractFailed value)?  extractFailed,TResult? Function( DownloadFailure_ChangedOnServer value)?  changedOnServer,TResult? Function( DownloadFailure_Interrupted value)?  interrupted,TResult? Function( DownloadFailure_Other value)?  other,}){
final _that = this;
switch (_that) {
case DownloadFailure_Offline() when offline != null:
return offline(_that);case DownloadFailure_Server() when server != null:
return server(_that);case DownloadFailure_NotOnServer() when notOnServer != null:
return notOnServer(_that);case DownloadFailure_SignInRefused() when signInRefused != null:
return signInRefused(_that);case DownloadFailure_DiskFull() when diskFull != null:
return diskFull(_that);case DownloadFailure_NotEnoughSpace() when notEnoughSpace != null:
return notEnoughSpace(_that);case DownloadFailure_WriteFailed() when writeFailed != null:
return writeFailed(_that);case DownloadFailure_Checksum() when checksum != null:
return checksum(_that);case DownloadFailure_ExtractFailed() when extractFailed != null:
return extractFailed(_that);case DownloadFailure_ChangedOnServer() when changedOnServer != null:
return changedOnServer(_that);case DownloadFailure_Interrupted() when interrupted != null:
return interrupted(_that);case DownloadFailure_Other() when other != null:
return other(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  offline,TResult Function( String detail)?  server,TResult Function()?  notOnServer,TResult Function()?  signInRefused,TResult Function()?  diskFull,TResult Function( BigInt needed,  BigInt available)?  notEnoughSpace,TResult Function( String detail)?  writeFailed,TResult Function( String detail)?  checksum,TResult Function( String detail)?  extractFailed,TResult Function( String file)?  changedOnServer,TResult Function( String detail)?  interrupted,TResult Function( String detail)?  other,required TResult orElse(),}) {final _that = this;
switch (_that) {
case DownloadFailure_Offline() when offline != null:
return offline();case DownloadFailure_Server() when server != null:
return server(_that.detail);case DownloadFailure_NotOnServer() when notOnServer != null:
return notOnServer();case DownloadFailure_SignInRefused() when signInRefused != null:
return signInRefused();case DownloadFailure_DiskFull() when diskFull != null:
return diskFull();case DownloadFailure_NotEnoughSpace() when notEnoughSpace != null:
return notEnoughSpace(_that.needed,_that.available);case DownloadFailure_WriteFailed() when writeFailed != null:
return writeFailed(_that.detail);case DownloadFailure_Checksum() when checksum != null:
return checksum(_that.detail);case DownloadFailure_ExtractFailed() when extractFailed != null:
return extractFailed(_that.detail);case DownloadFailure_ChangedOnServer() when changedOnServer != null:
return changedOnServer(_that.file);case DownloadFailure_Interrupted() when interrupted != null:
return interrupted(_that.detail);case DownloadFailure_Other() when other != null:
return other(_that.detail);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  offline,required TResult Function( String detail)  server,required TResult Function()  notOnServer,required TResult Function()  signInRefused,required TResult Function()  diskFull,required TResult Function( BigInt needed,  BigInt available)  notEnoughSpace,required TResult Function( String detail)  writeFailed,required TResult Function( String detail)  checksum,required TResult Function( String detail)  extractFailed,required TResult Function( String file)  changedOnServer,required TResult Function( String detail)  interrupted,required TResult Function( String detail)  other,}) {final _that = this;
switch (_that) {
case DownloadFailure_Offline():
return offline();case DownloadFailure_Server():
return server(_that.detail);case DownloadFailure_NotOnServer():
return notOnServer();case DownloadFailure_SignInRefused():
return signInRefused();case DownloadFailure_DiskFull():
return diskFull();case DownloadFailure_NotEnoughSpace():
return notEnoughSpace(_that.needed,_that.available);case DownloadFailure_WriteFailed():
return writeFailed(_that.detail);case DownloadFailure_Checksum():
return checksum(_that.detail);case DownloadFailure_ExtractFailed():
return extractFailed(_that.detail);case DownloadFailure_ChangedOnServer():
return changedOnServer(_that.file);case DownloadFailure_Interrupted():
return interrupted(_that.detail);case DownloadFailure_Other():
return other(_that.detail);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  offline,TResult? Function( String detail)?  server,TResult? Function()?  notOnServer,TResult? Function()?  signInRefused,TResult? Function()?  diskFull,TResult? Function( BigInt needed,  BigInt available)?  notEnoughSpace,TResult? Function( String detail)?  writeFailed,TResult? Function( String detail)?  checksum,TResult? Function( String detail)?  extractFailed,TResult? Function( String file)?  changedOnServer,TResult? Function( String detail)?  interrupted,TResult? Function( String detail)?  other,}) {final _that = this;
switch (_that) {
case DownloadFailure_Offline() when offline != null:
return offline();case DownloadFailure_Server() when server != null:
return server(_that.detail);case DownloadFailure_NotOnServer() when notOnServer != null:
return notOnServer();case DownloadFailure_SignInRefused() when signInRefused != null:
return signInRefused();case DownloadFailure_DiskFull() when diskFull != null:
return diskFull();case DownloadFailure_NotEnoughSpace() when notEnoughSpace != null:
return notEnoughSpace(_that.needed,_that.available);case DownloadFailure_WriteFailed() when writeFailed != null:
return writeFailed(_that.detail);case DownloadFailure_Checksum() when checksum != null:
return checksum(_that.detail);case DownloadFailure_ExtractFailed() when extractFailed != null:
return extractFailed(_that.detail);case DownloadFailure_ChangedOnServer() when changedOnServer != null:
return changedOnServer(_that.file);case DownloadFailure_Interrupted() when interrupted != null:
return interrupted(_that.detail);case DownloadFailure_Other() when other != null:
return other(_that.detail);case _:
  return null;

}
}

}

/// @nodoc


class DownloadFailure_Offline extends DownloadFailure {
  const DownloadFailure_Offline(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_Offline);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'DownloadFailure.offline()';
}


}




/// @nodoc


class DownloadFailure_Server extends DownloadFailure {
  const DownloadFailure_Server({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DownloadFailure_ServerCopyWith<DownloadFailure_Server> get copyWith => _$DownloadFailure_ServerCopyWithImpl<DownloadFailure_Server>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_Server&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'DownloadFailure.server(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $DownloadFailure_ServerCopyWith<$Res> implements $DownloadFailureCopyWith<$Res> {
  factory $DownloadFailure_ServerCopyWith(DownloadFailure_Server value, $Res Function(DownloadFailure_Server) _then) = _$DownloadFailure_ServerCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$DownloadFailure_ServerCopyWithImpl<$Res>
    implements $DownloadFailure_ServerCopyWith<$Res> {
  _$DownloadFailure_ServerCopyWithImpl(this._self, this._then);

  final DownloadFailure_Server _self;
  final $Res Function(DownloadFailure_Server) _then;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(DownloadFailure_Server(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class DownloadFailure_NotOnServer extends DownloadFailure {
  const DownloadFailure_NotOnServer(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_NotOnServer);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'DownloadFailure.notOnServer()';
}


}




/// @nodoc


class DownloadFailure_SignInRefused extends DownloadFailure {
  const DownloadFailure_SignInRefused(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_SignInRefused);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'DownloadFailure.signInRefused()';
}


}




/// @nodoc


class DownloadFailure_DiskFull extends DownloadFailure {
  const DownloadFailure_DiskFull(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_DiskFull);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'DownloadFailure.diskFull()';
}


}




/// @nodoc


class DownloadFailure_NotEnoughSpace extends DownloadFailure {
  const DownloadFailure_NotEnoughSpace({required this.needed, required this.available}): super._();
  

 final  BigInt needed;
 final  BigInt available;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DownloadFailure_NotEnoughSpaceCopyWith<DownloadFailure_NotEnoughSpace> get copyWith => _$DownloadFailure_NotEnoughSpaceCopyWithImpl<DownloadFailure_NotEnoughSpace>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_NotEnoughSpace&&(identical(other.needed, needed) || other.needed == needed)&&(identical(other.available, available) || other.available == available));
}


@override
int get hashCode {
    return Object.hash(runtimeType,needed,available);
}

@override
String toString() {
    return 'DownloadFailure.notEnoughSpace(needed: $needed, available: $available)';
}


}

/// @nodoc
abstract mixin class $DownloadFailure_NotEnoughSpaceCopyWith<$Res> implements $DownloadFailureCopyWith<$Res> {
  factory $DownloadFailure_NotEnoughSpaceCopyWith(DownloadFailure_NotEnoughSpace value, $Res Function(DownloadFailure_NotEnoughSpace) _then) = _$DownloadFailure_NotEnoughSpaceCopyWithImpl;
@useResult
$Res call({
 BigInt needed, BigInt available
});




}
/// @nodoc
class _$DownloadFailure_NotEnoughSpaceCopyWithImpl<$Res>
    implements $DownloadFailure_NotEnoughSpaceCopyWith<$Res> {
  _$DownloadFailure_NotEnoughSpaceCopyWithImpl(this._self, this._then);

  final DownloadFailure_NotEnoughSpace _self;
  final $Res Function(DownloadFailure_NotEnoughSpace) _then;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? needed = null,Object? available = null,}) {
  return _then(DownloadFailure_NotEnoughSpace(
needed: null == needed ? _self.needed : needed // ignore: cast_nullable_to_non_nullable
as BigInt,available: null == available ? _self.available : available // ignore: cast_nullable_to_non_nullable
as BigInt,
  ));
}


}

/// @nodoc


class DownloadFailure_WriteFailed extends DownloadFailure {
  const DownloadFailure_WriteFailed({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DownloadFailure_WriteFailedCopyWith<DownloadFailure_WriteFailed> get copyWith => _$DownloadFailure_WriteFailedCopyWithImpl<DownloadFailure_WriteFailed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_WriteFailed&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'DownloadFailure.writeFailed(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $DownloadFailure_WriteFailedCopyWith<$Res> implements $DownloadFailureCopyWith<$Res> {
  factory $DownloadFailure_WriteFailedCopyWith(DownloadFailure_WriteFailed value, $Res Function(DownloadFailure_WriteFailed) _then) = _$DownloadFailure_WriteFailedCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$DownloadFailure_WriteFailedCopyWithImpl<$Res>
    implements $DownloadFailure_WriteFailedCopyWith<$Res> {
  _$DownloadFailure_WriteFailedCopyWithImpl(this._self, this._then);

  final DownloadFailure_WriteFailed _self;
  final $Res Function(DownloadFailure_WriteFailed) _then;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(DownloadFailure_WriteFailed(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class DownloadFailure_Checksum extends DownloadFailure {
  const DownloadFailure_Checksum({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DownloadFailure_ChecksumCopyWith<DownloadFailure_Checksum> get copyWith => _$DownloadFailure_ChecksumCopyWithImpl<DownloadFailure_Checksum>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_Checksum&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'DownloadFailure.checksum(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $DownloadFailure_ChecksumCopyWith<$Res> implements $DownloadFailureCopyWith<$Res> {
  factory $DownloadFailure_ChecksumCopyWith(DownloadFailure_Checksum value, $Res Function(DownloadFailure_Checksum) _then) = _$DownloadFailure_ChecksumCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$DownloadFailure_ChecksumCopyWithImpl<$Res>
    implements $DownloadFailure_ChecksumCopyWith<$Res> {
  _$DownloadFailure_ChecksumCopyWithImpl(this._self, this._then);

  final DownloadFailure_Checksum _self;
  final $Res Function(DownloadFailure_Checksum) _then;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(DownloadFailure_Checksum(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class DownloadFailure_ExtractFailed extends DownloadFailure {
  const DownloadFailure_ExtractFailed({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DownloadFailure_ExtractFailedCopyWith<DownloadFailure_ExtractFailed> get copyWith => _$DownloadFailure_ExtractFailedCopyWithImpl<DownloadFailure_ExtractFailed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_ExtractFailed&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'DownloadFailure.extractFailed(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $DownloadFailure_ExtractFailedCopyWith<$Res> implements $DownloadFailureCopyWith<$Res> {
  factory $DownloadFailure_ExtractFailedCopyWith(DownloadFailure_ExtractFailed value, $Res Function(DownloadFailure_ExtractFailed) _then) = _$DownloadFailure_ExtractFailedCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$DownloadFailure_ExtractFailedCopyWithImpl<$Res>
    implements $DownloadFailure_ExtractFailedCopyWith<$Res> {
  _$DownloadFailure_ExtractFailedCopyWithImpl(this._self, this._then);

  final DownloadFailure_ExtractFailed _self;
  final $Res Function(DownloadFailure_ExtractFailed) _then;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(DownloadFailure_ExtractFailed(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class DownloadFailure_ChangedOnServer extends DownloadFailure {
  const DownloadFailure_ChangedOnServer({required this.file}): super._();
  

 final  String file;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DownloadFailure_ChangedOnServerCopyWith<DownloadFailure_ChangedOnServer> get copyWith => _$DownloadFailure_ChangedOnServerCopyWithImpl<DownloadFailure_ChangedOnServer>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_ChangedOnServer&&(identical(other.file, file) || other.file == file));
}


@override
int get hashCode {
    return Object.hash(runtimeType,file);
}

@override
String toString() {
    return 'DownloadFailure.changedOnServer(file: $file)';
}


}

/// @nodoc
abstract mixin class $DownloadFailure_ChangedOnServerCopyWith<$Res> implements $DownloadFailureCopyWith<$Res> {
  factory $DownloadFailure_ChangedOnServerCopyWith(DownloadFailure_ChangedOnServer value, $Res Function(DownloadFailure_ChangedOnServer) _then) = _$DownloadFailure_ChangedOnServerCopyWithImpl;
@useResult
$Res call({
 String file
});




}
/// @nodoc
class _$DownloadFailure_ChangedOnServerCopyWithImpl<$Res>
    implements $DownloadFailure_ChangedOnServerCopyWith<$Res> {
  _$DownloadFailure_ChangedOnServerCopyWithImpl(this._self, this._then);

  final DownloadFailure_ChangedOnServer _self;
  final $Res Function(DownloadFailure_ChangedOnServer) _then;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? file = null,}) {
  return _then(DownloadFailure_ChangedOnServer(
file: null == file ? _self.file : file // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class DownloadFailure_Interrupted extends DownloadFailure {
  const DownloadFailure_Interrupted({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DownloadFailure_InterruptedCopyWith<DownloadFailure_Interrupted> get copyWith => _$DownloadFailure_InterruptedCopyWithImpl<DownloadFailure_Interrupted>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_Interrupted&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'DownloadFailure.interrupted(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $DownloadFailure_InterruptedCopyWith<$Res> implements $DownloadFailureCopyWith<$Res> {
  factory $DownloadFailure_InterruptedCopyWith(DownloadFailure_Interrupted value, $Res Function(DownloadFailure_Interrupted) _then) = _$DownloadFailure_InterruptedCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$DownloadFailure_InterruptedCopyWithImpl<$Res>
    implements $DownloadFailure_InterruptedCopyWith<$Res> {
  _$DownloadFailure_InterruptedCopyWithImpl(this._self, this._then);

  final DownloadFailure_Interrupted _self;
  final $Res Function(DownloadFailure_Interrupted) _then;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(DownloadFailure_Interrupted(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class DownloadFailure_Other extends DownloadFailure {
  const DownloadFailure_Other({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DownloadFailure_OtherCopyWith<DownloadFailure_Other> get copyWith => _$DownloadFailure_OtherCopyWithImpl<DownloadFailure_Other>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DownloadFailure_Other&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'DownloadFailure.other(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $DownloadFailure_OtherCopyWith<$Res> implements $DownloadFailureCopyWith<$Res> {
  factory $DownloadFailure_OtherCopyWith(DownloadFailure_Other value, $Res Function(DownloadFailure_Other) _then) = _$DownloadFailure_OtherCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$DownloadFailure_OtherCopyWithImpl<$Res>
    implements $DownloadFailure_OtherCopyWith<$Res> {
  _$DownloadFailure_OtherCopyWithImpl(this._self, this._then);

  final DownloadFailure_Other _self;
  final $Res Function(DownloadFailure_Other) _then;

/// Create a copy of DownloadFailure
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(DownloadFailure_Other(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  notInstalled,TResult Function()?  queued,TResult Function( double progress)?  downloading,TResult Function( double progress)?  paused,TResult Function()?  installed,TResult Function( DownloadFailure failure)?  failed,TResult Function()?  missing,TResult Function()?  orphaned,required TResult orElse(),}) {final _that = this;
switch (_that) {
case InstallStatus_NotInstalled() when notInstalled != null:
return notInstalled();case InstallStatus_Queued() when queued != null:
return queued();case InstallStatus_Downloading() when downloading != null:
return downloading(_that.progress);case InstallStatus_Paused() when paused != null:
return paused(_that.progress);case InstallStatus_Installed() when installed != null:
return installed();case InstallStatus_Failed() when failed != null:
return failed(_that.failure);case InstallStatus_Missing() when missing != null:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  notInstalled,required TResult Function()  queued,required TResult Function( double progress)  downloading,required TResult Function( double progress)  paused,required TResult Function()  installed,required TResult Function( DownloadFailure failure)  failed,required TResult Function()  missing,required TResult Function()  orphaned,}) {final _that = this;
switch (_that) {
case InstallStatus_NotInstalled():
return notInstalled();case InstallStatus_Queued():
return queued();case InstallStatus_Downloading():
return downloading(_that.progress);case InstallStatus_Paused():
return paused(_that.progress);case InstallStatus_Installed():
return installed();case InstallStatus_Failed():
return failed(_that.failure);case InstallStatus_Missing():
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  notInstalled,TResult? Function()?  queued,TResult? Function( double progress)?  downloading,TResult? Function( double progress)?  paused,TResult? Function()?  installed,TResult? Function( DownloadFailure failure)?  failed,TResult? Function()?  missing,TResult? Function()?  orphaned,}) {final _that = this;
switch (_that) {
case InstallStatus_NotInstalled() when notInstalled != null:
return notInstalled();case InstallStatus_Queued() when queued != null:
return queued();case InstallStatus_Downloading() when downloading != null:
return downloading(_that.progress);case InstallStatus_Paused() when paused != null:
return paused(_that.progress);case InstallStatus_Installed() when installed != null:
return installed();case InstallStatus_Failed() when failed != null:
return failed(_that.failure);case InstallStatus_Missing() when missing != null:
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
  const InstallStatus_Failed({required this.failure}): super._();
  

 final  DownloadFailure failure;

/// Create a copy of InstallStatus
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$InstallStatus_FailedCopyWith<InstallStatus_Failed> get copyWith => _$InstallStatus_FailedCopyWithImpl<InstallStatus_Failed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is InstallStatus_Failed&&(identical(other.failure, failure) || other.failure == failure));
}


@override
int get hashCode {
    return Object.hash(runtimeType,failure);
}

@override
String toString() {
    return 'InstallStatus.failed(failure: $failure)';
}


}

/// @nodoc
abstract mixin class $InstallStatus_FailedCopyWith<$Res> implements $InstallStatusCopyWith<$Res> {
  factory $InstallStatus_FailedCopyWith(InstallStatus_Failed value, $Res Function(InstallStatus_Failed) _then) = _$InstallStatus_FailedCopyWithImpl;
@useResult
$Res call({
 DownloadFailure failure
});


$DownloadFailureCopyWith<$Res> get failure;

}
/// @nodoc
class _$InstallStatus_FailedCopyWithImpl<$Res>
    implements $InstallStatus_FailedCopyWith<$Res> {
  _$InstallStatus_FailedCopyWithImpl(this._self, this._then);

  final InstallStatus_Failed _self;
  final $Res Function(InstallStatus_Failed) _then;

/// Create a copy of InstallStatus
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? failure = null,}) {
  return _then(InstallStatus_Failed(
failure: null == failure ? _self.failure : failure // ignore: cast_nullable_to_non_nullable
as DownloadFailure,
  ));
}

/// Create a copy of InstallStatus
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DownloadFailureCopyWith<$Res> get failure {
  
  return $DownloadFailureCopyWith<$Res>(_self.failure, (value) {
    return _then(_self.copyWith(failure: value));
  });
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
mixin _$LaunchError {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LaunchError);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'LaunchError()';
}


}

/// @nodoc
class $LaunchErrorCopyWith<$Res>  {
$LaunchErrorCopyWith(LaunchError _, $Res Function(LaunchError) __);
}


/// Adds pattern-matching-related methods to [LaunchError].
extension LaunchErrorPatterns on LaunchError {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( LaunchError_AlreadyRunning value)?  alreadyRunning,TResult Function( LaunchError_PrivateInstall value)?  privateInstall,TResult Function( LaunchError_WrongInstall value)?  wrongInstall,TResult Function( LaunchError_NeedsExtraction value)?  needsExtraction,TResult Function( LaunchError_NeedsPlaylist value)?  needsPlaylist,TResult Function( LaunchError_Setup value)?  setup,TResult Function( LaunchError_Prepare value)?  prepare,TResult Function( LaunchError_StartFailed value)?  startFailed,TResult Function( LaunchError_ConflictNotResolved value)?  conflictNotResolved,required TResult orElse(),}){
final _that = this;
switch (_that) {
case LaunchError_AlreadyRunning() when alreadyRunning != null:
return alreadyRunning(_that);case LaunchError_PrivateInstall() when privateInstall != null:
return privateInstall(_that);case LaunchError_WrongInstall() when wrongInstall != null:
return wrongInstall(_that);case LaunchError_NeedsExtraction() when needsExtraction != null:
return needsExtraction(_that);case LaunchError_NeedsPlaylist() when needsPlaylist != null:
return needsPlaylist(_that);case LaunchError_Setup() when setup != null:
return setup(_that);case LaunchError_Prepare() when prepare != null:
return prepare(_that);case LaunchError_StartFailed() when startFailed != null:
return startFailed(_that);case LaunchError_ConflictNotResolved() when conflictNotResolved != null:
return conflictNotResolved(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( LaunchError_AlreadyRunning value)  alreadyRunning,required TResult Function( LaunchError_PrivateInstall value)  privateInstall,required TResult Function( LaunchError_WrongInstall value)  wrongInstall,required TResult Function( LaunchError_NeedsExtraction value)  needsExtraction,required TResult Function( LaunchError_NeedsPlaylist value)  needsPlaylist,required TResult Function( LaunchError_Setup value)  setup,required TResult Function( LaunchError_Prepare value)  prepare,required TResult Function( LaunchError_StartFailed value)  startFailed,required TResult Function( LaunchError_ConflictNotResolved value)  conflictNotResolved,}){
final _that = this;
switch (_that) {
case LaunchError_AlreadyRunning():
return alreadyRunning(_that);case LaunchError_PrivateInstall():
return privateInstall(_that);case LaunchError_WrongInstall():
return wrongInstall(_that);case LaunchError_NeedsExtraction():
return needsExtraction(_that);case LaunchError_NeedsPlaylist():
return needsPlaylist(_that);case LaunchError_Setup():
return setup(_that);case LaunchError_Prepare():
return prepare(_that);case LaunchError_StartFailed():
return startFailed(_that);case LaunchError_ConflictNotResolved():
return conflictNotResolved(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( LaunchError_AlreadyRunning value)?  alreadyRunning,TResult? Function( LaunchError_PrivateInstall value)?  privateInstall,TResult? Function( LaunchError_WrongInstall value)?  wrongInstall,TResult? Function( LaunchError_NeedsExtraction value)?  needsExtraction,TResult? Function( LaunchError_NeedsPlaylist value)?  needsPlaylist,TResult? Function( LaunchError_Setup value)?  setup,TResult? Function( LaunchError_Prepare value)?  prepare,TResult? Function( LaunchError_StartFailed value)?  startFailed,TResult? Function( LaunchError_ConflictNotResolved value)?  conflictNotResolved,}){
final _that = this;
switch (_that) {
case LaunchError_AlreadyRunning() when alreadyRunning != null:
return alreadyRunning(_that);case LaunchError_PrivateInstall() when privateInstall != null:
return privateInstall(_that);case LaunchError_WrongInstall() when wrongInstall != null:
return wrongInstall(_that);case LaunchError_NeedsExtraction() when needsExtraction != null:
return needsExtraction(_that);case LaunchError_NeedsPlaylist() when needsPlaylist != null:
return needsPlaylist(_that);case LaunchError_Setup() when setup != null:
return setup(_that);case LaunchError_Prepare() when prepare != null:
return prepare(_that);case LaunchError_StartFailed() when startFailed != null:
return startFailed(_that);case LaunchError_ConflictNotResolved() when conflictNotResolved != null:
return conflictNotResolved(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  alreadyRunning,TResult Function()?  privateInstall,TResult Function( String emulator)?  wrongInstall,TResult Function( String player)?  needsExtraction,TResult Function( String player)?  needsPlaylist,TResult Function( String detail)?  setup,TResult Function( String detail)?  prepare,TResult Function( String detail)?  startFailed,TResult Function( String detail)?  conflictNotResolved,required TResult orElse(),}) {final _that = this;
switch (_that) {
case LaunchError_AlreadyRunning() when alreadyRunning != null:
return alreadyRunning();case LaunchError_PrivateInstall() when privateInstall != null:
return privateInstall();case LaunchError_WrongInstall() when wrongInstall != null:
return wrongInstall(_that.emulator);case LaunchError_NeedsExtraction() when needsExtraction != null:
return needsExtraction(_that.player);case LaunchError_NeedsPlaylist() when needsPlaylist != null:
return needsPlaylist(_that.player);case LaunchError_Setup() when setup != null:
return setup(_that.detail);case LaunchError_Prepare() when prepare != null:
return prepare(_that.detail);case LaunchError_StartFailed() when startFailed != null:
return startFailed(_that.detail);case LaunchError_ConflictNotResolved() when conflictNotResolved != null:
return conflictNotResolved(_that.detail);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  alreadyRunning,required TResult Function()  privateInstall,required TResult Function( String emulator)  wrongInstall,required TResult Function( String player)  needsExtraction,required TResult Function( String player)  needsPlaylist,required TResult Function( String detail)  setup,required TResult Function( String detail)  prepare,required TResult Function( String detail)  startFailed,required TResult Function( String detail)  conflictNotResolved,}) {final _that = this;
switch (_that) {
case LaunchError_AlreadyRunning():
return alreadyRunning();case LaunchError_PrivateInstall():
return privateInstall();case LaunchError_WrongInstall():
return wrongInstall(_that.emulator);case LaunchError_NeedsExtraction():
return needsExtraction(_that.player);case LaunchError_NeedsPlaylist():
return needsPlaylist(_that.player);case LaunchError_Setup():
return setup(_that.detail);case LaunchError_Prepare():
return prepare(_that.detail);case LaunchError_StartFailed():
return startFailed(_that.detail);case LaunchError_ConflictNotResolved():
return conflictNotResolved(_that.detail);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  alreadyRunning,TResult? Function()?  privateInstall,TResult? Function( String emulator)?  wrongInstall,TResult? Function( String player)?  needsExtraction,TResult? Function( String player)?  needsPlaylist,TResult? Function( String detail)?  setup,TResult? Function( String detail)?  prepare,TResult? Function( String detail)?  startFailed,TResult? Function( String detail)?  conflictNotResolved,}) {final _that = this;
switch (_that) {
case LaunchError_AlreadyRunning() when alreadyRunning != null:
return alreadyRunning();case LaunchError_PrivateInstall() when privateInstall != null:
return privateInstall();case LaunchError_WrongInstall() when wrongInstall != null:
return wrongInstall(_that.emulator);case LaunchError_NeedsExtraction() when needsExtraction != null:
return needsExtraction(_that.player);case LaunchError_NeedsPlaylist() when needsPlaylist != null:
return needsPlaylist(_that.player);case LaunchError_Setup() when setup != null:
return setup(_that.detail);case LaunchError_Prepare() when prepare != null:
return prepare(_that.detail);case LaunchError_StartFailed() when startFailed != null:
return startFailed(_that.detail);case LaunchError_ConflictNotResolved() when conflictNotResolved != null:
return conflictNotResolved(_that.detail);case _:
  return null;

}
}

}

/// @nodoc


class LaunchError_AlreadyRunning extends LaunchError {
  const LaunchError_AlreadyRunning(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LaunchError_AlreadyRunning);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'LaunchError.alreadyRunning()';
}


}




/// @nodoc


class LaunchError_PrivateInstall extends LaunchError {
  const LaunchError_PrivateInstall(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LaunchError_PrivateInstall);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'LaunchError.privateInstall()';
}


}




/// @nodoc


class LaunchError_WrongInstall extends LaunchError {
  const LaunchError_WrongInstall({required this.emulator}): super._();
  

 final  String emulator;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$LaunchError_WrongInstallCopyWith<LaunchError_WrongInstall> get copyWith => _$LaunchError_WrongInstallCopyWithImpl<LaunchError_WrongInstall>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LaunchError_WrongInstall&&(identical(other.emulator, emulator) || other.emulator == emulator));
}


@override
int get hashCode {
    return Object.hash(runtimeType,emulator);
}

@override
String toString() {
    return 'LaunchError.wrongInstall(emulator: $emulator)';
}


}

/// @nodoc
abstract mixin class $LaunchError_WrongInstallCopyWith<$Res> implements $LaunchErrorCopyWith<$Res> {
  factory $LaunchError_WrongInstallCopyWith(LaunchError_WrongInstall value, $Res Function(LaunchError_WrongInstall) _then) = _$LaunchError_WrongInstallCopyWithImpl;
@useResult
$Res call({
 String emulator
});




}
/// @nodoc
class _$LaunchError_WrongInstallCopyWithImpl<$Res>
    implements $LaunchError_WrongInstallCopyWith<$Res> {
  _$LaunchError_WrongInstallCopyWithImpl(this._self, this._then);

  final LaunchError_WrongInstall _self;
  final $Res Function(LaunchError_WrongInstall) _then;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? emulator = null,}) {
  return _then(LaunchError_WrongInstall(
emulator: null == emulator ? _self.emulator : emulator // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class LaunchError_NeedsExtraction extends LaunchError {
  const LaunchError_NeedsExtraction({required this.player}): super._();
  

 final  String player;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$LaunchError_NeedsExtractionCopyWith<LaunchError_NeedsExtraction> get copyWith => _$LaunchError_NeedsExtractionCopyWithImpl<LaunchError_NeedsExtraction>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LaunchError_NeedsExtraction&&(identical(other.player, player) || other.player == player));
}


@override
int get hashCode {
    return Object.hash(runtimeType,player);
}

@override
String toString() {
    return 'LaunchError.needsExtraction(player: $player)';
}


}

/// @nodoc
abstract mixin class $LaunchError_NeedsExtractionCopyWith<$Res> implements $LaunchErrorCopyWith<$Res> {
  factory $LaunchError_NeedsExtractionCopyWith(LaunchError_NeedsExtraction value, $Res Function(LaunchError_NeedsExtraction) _then) = _$LaunchError_NeedsExtractionCopyWithImpl;
@useResult
$Res call({
 String player
});




}
/// @nodoc
class _$LaunchError_NeedsExtractionCopyWithImpl<$Res>
    implements $LaunchError_NeedsExtractionCopyWith<$Res> {
  _$LaunchError_NeedsExtractionCopyWithImpl(this._self, this._then);

  final LaunchError_NeedsExtraction _self;
  final $Res Function(LaunchError_NeedsExtraction) _then;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? player = null,}) {
  return _then(LaunchError_NeedsExtraction(
player: null == player ? _self.player : player // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class LaunchError_NeedsPlaylist extends LaunchError {
  const LaunchError_NeedsPlaylist({required this.player}): super._();
  

 final  String player;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$LaunchError_NeedsPlaylistCopyWith<LaunchError_NeedsPlaylist> get copyWith => _$LaunchError_NeedsPlaylistCopyWithImpl<LaunchError_NeedsPlaylist>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LaunchError_NeedsPlaylist&&(identical(other.player, player) || other.player == player));
}


@override
int get hashCode {
    return Object.hash(runtimeType,player);
}

@override
String toString() {
    return 'LaunchError.needsPlaylist(player: $player)';
}


}

/// @nodoc
abstract mixin class $LaunchError_NeedsPlaylistCopyWith<$Res> implements $LaunchErrorCopyWith<$Res> {
  factory $LaunchError_NeedsPlaylistCopyWith(LaunchError_NeedsPlaylist value, $Res Function(LaunchError_NeedsPlaylist) _then) = _$LaunchError_NeedsPlaylistCopyWithImpl;
@useResult
$Res call({
 String player
});




}
/// @nodoc
class _$LaunchError_NeedsPlaylistCopyWithImpl<$Res>
    implements $LaunchError_NeedsPlaylistCopyWith<$Res> {
  _$LaunchError_NeedsPlaylistCopyWithImpl(this._self, this._then);

  final LaunchError_NeedsPlaylist _self;
  final $Res Function(LaunchError_NeedsPlaylist) _then;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? player = null,}) {
  return _then(LaunchError_NeedsPlaylist(
player: null == player ? _self.player : player // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class LaunchError_Setup extends LaunchError {
  const LaunchError_Setup({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$LaunchError_SetupCopyWith<LaunchError_Setup> get copyWith => _$LaunchError_SetupCopyWithImpl<LaunchError_Setup>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LaunchError_Setup&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'LaunchError.setup(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $LaunchError_SetupCopyWith<$Res> implements $LaunchErrorCopyWith<$Res> {
  factory $LaunchError_SetupCopyWith(LaunchError_Setup value, $Res Function(LaunchError_Setup) _then) = _$LaunchError_SetupCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$LaunchError_SetupCopyWithImpl<$Res>
    implements $LaunchError_SetupCopyWith<$Res> {
  _$LaunchError_SetupCopyWithImpl(this._self, this._then);

  final LaunchError_Setup _self;
  final $Res Function(LaunchError_Setup) _then;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(LaunchError_Setup(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class LaunchError_Prepare extends LaunchError {
  const LaunchError_Prepare({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$LaunchError_PrepareCopyWith<LaunchError_Prepare> get copyWith => _$LaunchError_PrepareCopyWithImpl<LaunchError_Prepare>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LaunchError_Prepare&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'LaunchError.prepare(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $LaunchError_PrepareCopyWith<$Res> implements $LaunchErrorCopyWith<$Res> {
  factory $LaunchError_PrepareCopyWith(LaunchError_Prepare value, $Res Function(LaunchError_Prepare) _then) = _$LaunchError_PrepareCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$LaunchError_PrepareCopyWithImpl<$Res>
    implements $LaunchError_PrepareCopyWith<$Res> {
  _$LaunchError_PrepareCopyWithImpl(this._self, this._then);

  final LaunchError_Prepare _self;
  final $Res Function(LaunchError_Prepare) _then;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(LaunchError_Prepare(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class LaunchError_StartFailed extends LaunchError {
  const LaunchError_StartFailed({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$LaunchError_StartFailedCopyWith<LaunchError_StartFailed> get copyWith => _$LaunchError_StartFailedCopyWithImpl<LaunchError_StartFailed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LaunchError_StartFailed&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'LaunchError.startFailed(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $LaunchError_StartFailedCopyWith<$Res> implements $LaunchErrorCopyWith<$Res> {
  factory $LaunchError_StartFailedCopyWith(LaunchError_StartFailed value, $Res Function(LaunchError_StartFailed) _then) = _$LaunchError_StartFailedCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$LaunchError_StartFailedCopyWithImpl<$Res>
    implements $LaunchError_StartFailedCopyWith<$Res> {
  _$LaunchError_StartFailedCopyWithImpl(this._self, this._then);

  final LaunchError_StartFailed _self;
  final $Res Function(LaunchError_StartFailed) _then;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(LaunchError_StartFailed(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class LaunchError_ConflictNotResolved extends LaunchError {
  const LaunchError_ConflictNotResolved({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$LaunchError_ConflictNotResolvedCopyWith<LaunchError_ConflictNotResolved> get copyWith => _$LaunchError_ConflictNotResolvedCopyWithImpl<LaunchError_ConflictNotResolved>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LaunchError_ConflictNotResolved&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'LaunchError.conflictNotResolved(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $LaunchError_ConflictNotResolvedCopyWith<$Res> implements $LaunchErrorCopyWith<$Res> {
  factory $LaunchError_ConflictNotResolvedCopyWith(LaunchError_ConflictNotResolved value, $Res Function(LaunchError_ConflictNotResolved) _then) = _$LaunchError_ConflictNotResolvedCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$LaunchError_ConflictNotResolvedCopyWithImpl<$Res>
    implements $LaunchError_ConflictNotResolvedCopyWith<$Res> {
  _$LaunchError_ConflictNotResolvedCopyWithImpl(this._self, this._then);

  final LaunchError_ConflictNotResolved _self;
  final $Res Function(LaunchError_ConflictNotResolved) _then;

/// Create a copy of LaunchError
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(LaunchError_ConflictNotResolved(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$Notice {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'Notice()';
}


}

/// @nodoc
class $NoticeCopyWith<$Res>  {
$NoticeCopyWith(Notice _, $Res Function(Notice) __);
}


/// Adds pattern-matching-related methods to [Notice].
extension NoticePatterns on Notice {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( Notice_SaveUploaded value)?  saveUploaded,TResult Function( Notice_SaveDownloaded value)?  saveDownloaded,TResult Function( Notice_SavedOffline value)?  savedOffline,TResult Function( Notice_SignInRefused value)?  signInRefused,TResult Function( Notice_SavesUnreadable value)?  savesUnreadable,TResult Function( Notice_DownloadFailed value)?  downloadFailed,TResult Function( Notice_DownloadedNeedsEmulator value)?  downloadedNeedsEmulator,TResult Function( Notice_DownloadedFilesMissing value)?  downloadedFilesMissing,TResult Function( Notice_LaunchFailed value)?  launchFailed,TResult Function( Notice_SessionSaveFailed value)?  sessionSaveFailed,TResult Function( Notice_RemovalsHeld value)?  removalsHeld,TResult Function( Notice_KeystoreUnavailable value)?  keystoreUnavailable,TResult Function( Notice_ConflictAnswered value)?  conflictAnswered,TResult Function( Notice_SyncFinished value)?  syncFinished,required TResult orElse(),}){
final _that = this;
switch (_that) {
case Notice_SaveUploaded() when saveUploaded != null:
return saveUploaded(_that);case Notice_SaveDownloaded() when saveDownloaded != null:
return saveDownloaded(_that);case Notice_SavedOffline() when savedOffline != null:
return savedOffline(_that);case Notice_SignInRefused() when signInRefused != null:
return signInRefused(_that);case Notice_SavesUnreadable() when savesUnreadable != null:
return savesUnreadable(_that);case Notice_DownloadFailed() when downloadFailed != null:
return downloadFailed(_that);case Notice_DownloadedNeedsEmulator() when downloadedNeedsEmulator != null:
return downloadedNeedsEmulator(_that);case Notice_DownloadedFilesMissing() when downloadedFilesMissing != null:
return downloadedFilesMissing(_that);case Notice_LaunchFailed() when launchFailed != null:
return launchFailed(_that);case Notice_SessionSaveFailed() when sessionSaveFailed != null:
return sessionSaveFailed(_that);case Notice_RemovalsHeld() when removalsHeld != null:
return removalsHeld(_that);case Notice_KeystoreUnavailable() when keystoreUnavailable != null:
return keystoreUnavailable(_that);case Notice_ConflictAnswered() when conflictAnswered != null:
return conflictAnswered(_that);case Notice_SyncFinished() when syncFinished != null:
return syncFinished(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( Notice_SaveUploaded value)  saveUploaded,required TResult Function( Notice_SaveDownloaded value)  saveDownloaded,required TResult Function( Notice_SavedOffline value)  savedOffline,required TResult Function( Notice_SignInRefused value)  signInRefused,required TResult Function( Notice_SavesUnreadable value)  savesUnreadable,required TResult Function( Notice_DownloadFailed value)  downloadFailed,required TResult Function( Notice_DownloadedNeedsEmulator value)  downloadedNeedsEmulator,required TResult Function( Notice_DownloadedFilesMissing value)  downloadedFilesMissing,required TResult Function( Notice_LaunchFailed value)  launchFailed,required TResult Function( Notice_SessionSaveFailed value)  sessionSaveFailed,required TResult Function( Notice_RemovalsHeld value)  removalsHeld,required TResult Function( Notice_KeystoreUnavailable value)  keystoreUnavailable,required TResult Function( Notice_ConflictAnswered value)  conflictAnswered,required TResult Function( Notice_SyncFinished value)  syncFinished,}){
final _that = this;
switch (_that) {
case Notice_SaveUploaded():
return saveUploaded(_that);case Notice_SaveDownloaded():
return saveDownloaded(_that);case Notice_SavedOffline():
return savedOffline(_that);case Notice_SignInRefused():
return signInRefused(_that);case Notice_SavesUnreadable():
return savesUnreadable(_that);case Notice_DownloadFailed():
return downloadFailed(_that);case Notice_DownloadedNeedsEmulator():
return downloadedNeedsEmulator(_that);case Notice_DownloadedFilesMissing():
return downloadedFilesMissing(_that);case Notice_LaunchFailed():
return launchFailed(_that);case Notice_SessionSaveFailed():
return sessionSaveFailed(_that);case Notice_RemovalsHeld():
return removalsHeld(_that);case Notice_KeystoreUnavailable():
return keystoreUnavailable(_that);case Notice_ConflictAnswered():
return conflictAnswered(_that);case Notice_SyncFinished():
return syncFinished(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( Notice_SaveUploaded value)?  saveUploaded,TResult? Function( Notice_SaveDownloaded value)?  saveDownloaded,TResult? Function( Notice_SavedOffline value)?  savedOffline,TResult? Function( Notice_SignInRefused value)?  signInRefused,TResult? Function( Notice_SavesUnreadable value)?  savesUnreadable,TResult? Function( Notice_DownloadFailed value)?  downloadFailed,TResult? Function( Notice_DownloadedNeedsEmulator value)?  downloadedNeedsEmulator,TResult? Function( Notice_DownloadedFilesMissing value)?  downloadedFilesMissing,TResult? Function( Notice_LaunchFailed value)?  launchFailed,TResult? Function( Notice_SessionSaveFailed value)?  sessionSaveFailed,TResult? Function( Notice_RemovalsHeld value)?  removalsHeld,TResult? Function( Notice_KeystoreUnavailable value)?  keystoreUnavailable,TResult? Function( Notice_ConflictAnswered value)?  conflictAnswered,TResult? Function( Notice_SyncFinished value)?  syncFinished,}){
final _that = this;
switch (_that) {
case Notice_SaveUploaded() when saveUploaded != null:
return saveUploaded(_that);case Notice_SaveDownloaded() when saveDownloaded != null:
return saveDownloaded(_that);case Notice_SavedOffline() when savedOffline != null:
return savedOffline(_that);case Notice_SignInRefused() when signInRefused != null:
return signInRefused(_that);case Notice_SavesUnreadable() when savesUnreadable != null:
return savesUnreadable(_that);case Notice_DownloadFailed() when downloadFailed != null:
return downloadFailed(_that);case Notice_DownloadedNeedsEmulator() when downloadedNeedsEmulator != null:
return downloadedNeedsEmulator(_that);case Notice_DownloadedFilesMissing() when downloadedFilesMissing != null:
return downloadedFilesMissing(_that);case Notice_LaunchFailed() when launchFailed != null:
return launchFailed(_that);case Notice_SessionSaveFailed() when sessionSaveFailed != null:
return sessionSaveFailed(_that);case Notice_RemovalsHeld() when removalsHeld != null:
return removalsHeld(_that);case Notice_KeystoreUnavailable() when keystoreUnavailable != null:
return keystoreUnavailable(_that);case Notice_ConflictAnswered() when conflictAnswered != null:
return conflictAnswered(_that);case Notice_SyncFinished() when syncFinished != null:
return syncFinished(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  saveUploaded,TResult Function()?  saveDownloaded,TResult Function()?  savedOffline,TResult Function()?  signInRefused,TResult Function( String reason)?  savesUnreadable,TResult Function( String gameName,  DownloadFailure failure)?  downloadFailed,TResult Function( String platformName)?  downloadedNeedsEmulator,TResult Function()?  downloadedFilesMissing,TResult Function( LaunchError error)?  launchFailed,TResult Function( String detail)?  sessionSaveFailed,TResult Function( int count)?  removalsHeld,TResult Function()?  keystoreUnavailable,TResult Function( ConflictChoiceDto choice)?  conflictAnswered,TResult Function( int games)?  syncFinished,required TResult orElse(),}) {final _that = this;
switch (_that) {
case Notice_SaveUploaded() when saveUploaded != null:
return saveUploaded();case Notice_SaveDownloaded() when saveDownloaded != null:
return saveDownloaded();case Notice_SavedOffline() when savedOffline != null:
return savedOffline();case Notice_SignInRefused() when signInRefused != null:
return signInRefused();case Notice_SavesUnreadable() when savesUnreadable != null:
return savesUnreadable(_that.reason);case Notice_DownloadFailed() when downloadFailed != null:
return downloadFailed(_that.gameName,_that.failure);case Notice_DownloadedNeedsEmulator() when downloadedNeedsEmulator != null:
return downloadedNeedsEmulator(_that.platformName);case Notice_DownloadedFilesMissing() when downloadedFilesMissing != null:
return downloadedFilesMissing();case Notice_LaunchFailed() when launchFailed != null:
return launchFailed(_that.error);case Notice_SessionSaveFailed() when sessionSaveFailed != null:
return sessionSaveFailed(_that.detail);case Notice_RemovalsHeld() when removalsHeld != null:
return removalsHeld(_that.count);case Notice_KeystoreUnavailable() when keystoreUnavailable != null:
return keystoreUnavailable();case Notice_ConflictAnswered() when conflictAnswered != null:
return conflictAnswered(_that.choice);case Notice_SyncFinished() when syncFinished != null:
return syncFinished(_that.games);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  saveUploaded,required TResult Function()  saveDownloaded,required TResult Function()  savedOffline,required TResult Function()  signInRefused,required TResult Function( String reason)  savesUnreadable,required TResult Function( String gameName,  DownloadFailure failure)  downloadFailed,required TResult Function( String platformName)  downloadedNeedsEmulator,required TResult Function()  downloadedFilesMissing,required TResult Function( LaunchError error)  launchFailed,required TResult Function( String detail)  sessionSaveFailed,required TResult Function( int count)  removalsHeld,required TResult Function()  keystoreUnavailable,required TResult Function( ConflictChoiceDto choice)  conflictAnswered,required TResult Function( int games)  syncFinished,}) {final _that = this;
switch (_that) {
case Notice_SaveUploaded():
return saveUploaded();case Notice_SaveDownloaded():
return saveDownloaded();case Notice_SavedOffline():
return savedOffline();case Notice_SignInRefused():
return signInRefused();case Notice_SavesUnreadable():
return savesUnreadable(_that.reason);case Notice_DownloadFailed():
return downloadFailed(_that.gameName,_that.failure);case Notice_DownloadedNeedsEmulator():
return downloadedNeedsEmulator(_that.platformName);case Notice_DownloadedFilesMissing():
return downloadedFilesMissing();case Notice_LaunchFailed():
return launchFailed(_that.error);case Notice_SessionSaveFailed():
return sessionSaveFailed(_that.detail);case Notice_RemovalsHeld():
return removalsHeld(_that.count);case Notice_KeystoreUnavailable():
return keystoreUnavailable();case Notice_ConflictAnswered():
return conflictAnswered(_that.choice);case Notice_SyncFinished():
return syncFinished(_that.games);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  saveUploaded,TResult? Function()?  saveDownloaded,TResult? Function()?  savedOffline,TResult? Function()?  signInRefused,TResult? Function( String reason)?  savesUnreadable,TResult? Function( String gameName,  DownloadFailure failure)?  downloadFailed,TResult? Function( String platformName)?  downloadedNeedsEmulator,TResult? Function()?  downloadedFilesMissing,TResult? Function( LaunchError error)?  launchFailed,TResult? Function( String detail)?  sessionSaveFailed,TResult? Function( int count)?  removalsHeld,TResult? Function()?  keystoreUnavailable,TResult? Function( ConflictChoiceDto choice)?  conflictAnswered,TResult? Function( int games)?  syncFinished,}) {final _that = this;
switch (_that) {
case Notice_SaveUploaded() when saveUploaded != null:
return saveUploaded();case Notice_SaveDownloaded() when saveDownloaded != null:
return saveDownloaded();case Notice_SavedOffline() when savedOffline != null:
return savedOffline();case Notice_SignInRefused() when signInRefused != null:
return signInRefused();case Notice_SavesUnreadable() when savesUnreadable != null:
return savesUnreadable(_that.reason);case Notice_DownloadFailed() when downloadFailed != null:
return downloadFailed(_that.gameName,_that.failure);case Notice_DownloadedNeedsEmulator() when downloadedNeedsEmulator != null:
return downloadedNeedsEmulator(_that.platformName);case Notice_DownloadedFilesMissing() when downloadedFilesMissing != null:
return downloadedFilesMissing();case Notice_LaunchFailed() when launchFailed != null:
return launchFailed(_that.error);case Notice_SessionSaveFailed() when sessionSaveFailed != null:
return sessionSaveFailed(_that.detail);case Notice_RemovalsHeld() when removalsHeld != null:
return removalsHeld(_that.count);case Notice_KeystoreUnavailable() when keystoreUnavailable != null:
return keystoreUnavailable();case Notice_ConflictAnswered() when conflictAnswered != null:
return conflictAnswered(_that.choice);case Notice_SyncFinished() when syncFinished != null:
return syncFinished(_that.games);case _:
  return null;

}
}

}

/// @nodoc


class Notice_SaveUploaded extends Notice {
  const Notice_SaveUploaded(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_SaveUploaded);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'Notice.saveUploaded()';
}


}




/// @nodoc


class Notice_SaveDownloaded extends Notice {
  const Notice_SaveDownloaded(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_SaveDownloaded);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'Notice.saveDownloaded()';
}


}




/// @nodoc


class Notice_SavedOffline extends Notice {
  const Notice_SavedOffline(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_SavedOffline);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'Notice.savedOffline()';
}


}




/// @nodoc


class Notice_SignInRefused extends Notice {
  const Notice_SignInRefused(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_SignInRefused);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'Notice.signInRefused()';
}


}




/// @nodoc


class Notice_SavesUnreadable extends Notice {
  const Notice_SavesUnreadable({required this.reason}): super._();
  

 final  String reason;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Notice_SavesUnreadableCopyWith<Notice_SavesUnreadable> get copyWith => _$Notice_SavesUnreadableCopyWithImpl<Notice_SavesUnreadable>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_SavesUnreadable&&(identical(other.reason, reason) || other.reason == reason));
}


@override
int get hashCode {
    return Object.hash(runtimeType,reason);
}

@override
String toString() {
    return 'Notice.savesUnreadable(reason: $reason)';
}


}

/// @nodoc
abstract mixin class $Notice_SavesUnreadableCopyWith<$Res> implements $NoticeCopyWith<$Res> {
  factory $Notice_SavesUnreadableCopyWith(Notice_SavesUnreadable value, $Res Function(Notice_SavesUnreadable) _then) = _$Notice_SavesUnreadableCopyWithImpl;
@useResult
$Res call({
 String reason
});




}
/// @nodoc
class _$Notice_SavesUnreadableCopyWithImpl<$Res>
    implements $Notice_SavesUnreadableCopyWith<$Res> {
  _$Notice_SavesUnreadableCopyWithImpl(this._self, this._then);

  final Notice_SavesUnreadable _self;
  final $Res Function(Notice_SavesUnreadable) _then;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? reason = null,}) {
  return _then(Notice_SavesUnreadable(
reason: null == reason ? _self.reason : reason // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class Notice_DownloadFailed extends Notice {
  const Notice_DownloadFailed({required this.gameName, required this.failure}): super._();
  

 final  String gameName;
 final  DownloadFailure failure;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Notice_DownloadFailedCopyWith<Notice_DownloadFailed> get copyWith => _$Notice_DownloadFailedCopyWithImpl<Notice_DownloadFailed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_DownloadFailed&&(identical(other.gameName, gameName) || other.gameName == gameName)&&(identical(other.failure, failure) || other.failure == failure));
}


@override
int get hashCode {
    return Object.hash(runtimeType,gameName,failure);
}

@override
String toString() {
    return 'Notice.downloadFailed(gameName: $gameName, failure: $failure)';
}


}

/// @nodoc
abstract mixin class $Notice_DownloadFailedCopyWith<$Res> implements $NoticeCopyWith<$Res> {
  factory $Notice_DownloadFailedCopyWith(Notice_DownloadFailed value, $Res Function(Notice_DownloadFailed) _then) = _$Notice_DownloadFailedCopyWithImpl;
@useResult
$Res call({
 String gameName, DownloadFailure failure
});


$DownloadFailureCopyWith<$Res> get failure;

}
/// @nodoc
class _$Notice_DownloadFailedCopyWithImpl<$Res>
    implements $Notice_DownloadFailedCopyWith<$Res> {
  _$Notice_DownloadFailedCopyWithImpl(this._self, this._then);

  final Notice_DownloadFailed _self;
  final $Res Function(Notice_DownloadFailed) _then;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? gameName = null,Object? failure = null,}) {
  return _then(Notice_DownloadFailed(
gameName: null == gameName ? _self.gameName : gameName // ignore: cast_nullable_to_non_nullable
as String,failure: null == failure ? _self.failure : failure // ignore: cast_nullable_to_non_nullable
as DownloadFailure,
  ));
}

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DownloadFailureCopyWith<$Res> get failure {
  
  return $DownloadFailureCopyWith<$Res>(_self.failure, (value) {
    return _then(_self.copyWith(failure: value));
  });
}
}

/// @nodoc


class Notice_DownloadedNeedsEmulator extends Notice {
  const Notice_DownloadedNeedsEmulator({required this.platformName}): super._();
  

 final  String platformName;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Notice_DownloadedNeedsEmulatorCopyWith<Notice_DownloadedNeedsEmulator> get copyWith => _$Notice_DownloadedNeedsEmulatorCopyWithImpl<Notice_DownloadedNeedsEmulator>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_DownloadedNeedsEmulator&&(identical(other.platformName, platformName) || other.platformName == platformName));
}


@override
int get hashCode {
    return Object.hash(runtimeType,platformName);
}

@override
String toString() {
    return 'Notice.downloadedNeedsEmulator(platformName: $platformName)';
}


}

/// @nodoc
abstract mixin class $Notice_DownloadedNeedsEmulatorCopyWith<$Res> implements $NoticeCopyWith<$Res> {
  factory $Notice_DownloadedNeedsEmulatorCopyWith(Notice_DownloadedNeedsEmulator value, $Res Function(Notice_DownloadedNeedsEmulator) _then) = _$Notice_DownloadedNeedsEmulatorCopyWithImpl;
@useResult
$Res call({
 String platformName
});




}
/// @nodoc
class _$Notice_DownloadedNeedsEmulatorCopyWithImpl<$Res>
    implements $Notice_DownloadedNeedsEmulatorCopyWith<$Res> {
  _$Notice_DownloadedNeedsEmulatorCopyWithImpl(this._self, this._then);

  final Notice_DownloadedNeedsEmulator _self;
  final $Res Function(Notice_DownloadedNeedsEmulator) _then;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? platformName = null,}) {
  return _then(Notice_DownloadedNeedsEmulator(
platformName: null == platformName ? _self.platformName : platformName // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class Notice_DownloadedFilesMissing extends Notice {
  const Notice_DownloadedFilesMissing(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_DownloadedFilesMissing);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'Notice.downloadedFilesMissing()';
}


}




/// @nodoc


class Notice_LaunchFailed extends Notice {
  const Notice_LaunchFailed({required this.error}): super._();
  

 final  LaunchError error;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Notice_LaunchFailedCopyWith<Notice_LaunchFailed> get copyWith => _$Notice_LaunchFailedCopyWithImpl<Notice_LaunchFailed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_LaunchFailed&&(identical(other.error, error) || other.error == error));
}


@override
int get hashCode {
    return Object.hash(runtimeType,error);
}

@override
String toString() {
    return 'Notice.launchFailed(error: $error)';
}


}

/// @nodoc
abstract mixin class $Notice_LaunchFailedCopyWith<$Res> implements $NoticeCopyWith<$Res> {
  factory $Notice_LaunchFailedCopyWith(Notice_LaunchFailed value, $Res Function(Notice_LaunchFailed) _then) = _$Notice_LaunchFailedCopyWithImpl;
@useResult
$Res call({
 LaunchError error
});


$LaunchErrorCopyWith<$Res> get error;

}
/// @nodoc
class _$Notice_LaunchFailedCopyWithImpl<$Res>
    implements $Notice_LaunchFailedCopyWith<$Res> {
  _$Notice_LaunchFailedCopyWithImpl(this._self, this._then);

  final Notice_LaunchFailed _self;
  final $Res Function(Notice_LaunchFailed) _then;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? error = null,}) {
  return _then(Notice_LaunchFailed(
error: null == error ? _self.error : error // ignore: cast_nullable_to_non_nullable
as LaunchError,
  ));
}

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LaunchErrorCopyWith<$Res> get error {
  
  return $LaunchErrorCopyWith<$Res>(_self.error, (value) {
    return _then(_self.copyWith(error: value));
  });
}
}

/// @nodoc


class Notice_SessionSaveFailed extends Notice {
  const Notice_SessionSaveFailed({required this.detail}): super._();
  

 final  String detail;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Notice_SessionSaveFailedCopyWith<Notice_SessionSaveFailed> get copyWith => _$Notice_SessionSaveFailedCopyWithImpl<Notice_SessionSaveFailed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_SessionSaveFailed&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,detail);
}

@override
String toString() {
    return 'Notice.sessionSaveFailed(detail: $detail)';
}


}

/// @nodoc
abstract mixin class $Notice_SessionSaveFailedCopyWith<$Res> implements $NoticeCopyWith<$Res> {
  factory $Notice_SessionSaveFailedCopyWith(Notice_SessionSaveFailed value, $Res Function(Notice_SessionSaveFailed) _then) = _$Notice_SessionSaveFailedCopyWithImpl;
@useResult
$Res call({
 String detail
});




}
/// @nodoc
class _$Notice_SessionSaveFailedCopyWithImpl<$Res>
    implements $Notice_SessionSaveFailedCopyWith<$Res> {
  _$Notice_SessionSaveFailedCopyWithImpl(this._self, this._then);

  final Notice_SessionSaveFailed _self;
  final $Res Function(Notice_SessionSaveFailed) _then;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? detail = null,}) {
  return _then(Notice_SessionSaveFailed(
detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class Notice_RemovalsHeld extends Notice {
  const Notice_RemovalsHeld({required this.count}): super._();
  

 final  int count;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Notice_RemovalsHeldCopyWith<Notice_RemovalsHeld> get copyWith => _$Notice_RemovalsHeldCopyWithImpl<Notice_RemovalsHeld>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_RemovalsHeld&&(identical(other.count, count) || other.count == count));
}


@override
int get hashCode {
    return Object.hash(runtimeType,count);
}

@override
String toString() {
    return 'Notice.removalsHeld(count: $count)';
}


}

/// @nodoc
abstract mixin class $Notice_RemovalsHeldCopyWith<$Res> implements $NoticeCopyWith<$Res> {
  factory $Notice_RemovalsHeldCopyWith(Notice_RemovalsHeld value, $Res Function(Notice_RemovalsHeld) _then) = _$Notice_RemovalsHeldCopyWithImpl;
@useResult
$Res call({
 int count
});




}
/// @nodoc
class _$Notice_RemovalsHeldCopyWithImpl<$Res>
    implements $Notice_RemovalsHeldCopyWith<$Res> {
  _$Notice_RemovalsHeldCopyWithImpl(this._self, this._then);

  final Notice_RemovalsHeld _self;
  final $Res Function(Notice_RemovalsHeld) _then;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? count = null,}) {
  return _then(Notice_RemovalsHeld(
count: null == count ? _self.count : count // ignore: cast_nullable_to_non_nullable
as int,
  ));
}


}

/// @nodoc


class Notice_KeystoreUnavailable extends Notice {
  const Notice_KeystoreUnavailable(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_KeystoreUnavailable);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'Notice.keystoreUnavailable()';
}


}




/// @nodoc


class Notice_ConflictAnswered extends Notice {
  const Notice_ConflictAnswered({required this.choice}): super._();
  

 final  ConflictChoiceDto choice;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Notice_ConflictAnsweredCopyWith<Notice_ConflictAnswered> get copyWith => _$Notice_ConflictAnsweredCopyWithImpl<Notice_ConflictAnswered>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_ConflictAnswered&&(identical(other.choice, choice) || other.choice == choice));
}


@override
int get hashCode {
    return Object.hash(runtimeType,choice);
}

@override
String toString() {
    return 'Notice.conflictAnswered(choice: $choice)';
}


}

/// @nodoc
abstract mixin class $Notice_ConflictAnsweredCopyWith<$Res> implements $NoticeCopyWith<$Res> {
  factory $Notice_ConflictAnsweredCopyWith(Notice_ConflictAnswered value, $Res Function(Notice_ConflictAnswered) _then) = _$Notice_ConflictAnsweredCopyWithImpl;
@useResult
$Res call({
 ConflictChoiceDto choice
});




}
/// @nodoc
class _$Notice_ConflictAnsweredCopyWithImpl<$Res>
    implements $Notice_ConflictAnsweredCopyWith<$Res> {
  _$Notice_ConflictAnsweredCopyWithImpl(this._self, this._then);

  final Notice_ConflictAnswered _self;
  final $Res Function(Notice_ConflictAnswered) _then;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? choice = null,}) {
  return _then(Notice_ConflictAnswered(
choice: null == choice ? _self.choice : choice // ignore: cast_nullable_to_non_nullable
as ConflictChoiceDto,
  ));
}


}

/// @nodoc


class Notice_SyncFinished extends Notice {
  const Notice_SyncFinished({required this.games}): super._();
  

 final  int games;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Notice_SyncFinishedCopyWith<Notice_SyncFinished> get copyWith => _$Notice_SyncFinishedCopyWithImpl<Notice_SyncFinished>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Notice_SyncFinished&&(identical(other.games, games) || other.games == games));
}


@override
int get hashCode {
    return Object.hash(runtimeType,games);
}

@override
String toString() {
    return 'Notice.syncFinished(games: $games)';
}


}

/// @nodoc
abstract mixin class $Notice_SyncFinishedCopyWith<$Res> implements $NoticeCopyWith<$Res> {
  factory $Notice_SyncFinishedCopyWith(Notice_SyncFinished value, $Res Function(Notice_SyncFinished) _then) = _$Notice_SyncFinishedCopyWithImpl;
@useResult
$Res call({
 int games
});




}
/// @nodoc
class _$Notice_SyncFinishedCopyWithImpl<$Res>
    implements $Notice_SyncFinishedCopyWith<$Res> {
  _$Notice_SyncFinishedCopyWithImpl(this._self, this._then);

  final Notice_SyncFinished _self;
  final $Res Function(Notice_SyncFinished) _then;

/// Create a copy of Notice
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? games = null,}) {
  return _then(Notice_SyncFinished(
games: null == games ? _self.games : games // ignore: cast_nullable_to_non_nullable
as int,
  ));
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  launched,TResult Function()?  needsDownload,TResult Function( String platformName)?  needsEmulator,TResult Function( ConflictInfo conflict)?  conflict,TResult Function( LaunchError error)?  error,required TResult orElse(),}) {final _that = this;
switch (_that) {
case PlayOutcome_Launched() when launched != null:
return launched();case PlayOutcome_NeedsDownload() when needsDownload != null:
return needsDownload();case PlayOutcome_NeedsEmulator() when needsEmulator != null:
return needsEmulator(_that.platformName);case PlayOutcome_Conflict() when conflict != null:
return conflict(_that.conflict);case PlayOutcome_Error() when error != null:
return error(_that.error);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  launched,required TResult Function()  needsDownload,required TResult Function( String platformName)  needsEmulator,required TResult Function( ConflictInfo conflict)  conflict,required TResult Function( LaunchError error)  error,}) {final _that = this;
switch (_that) {
case PlayOutcome_Launched():
return launched();case PlayOutcome_NeedsDownload():
return needsDownload();case PlayOutcome_NeedsEmulator():
return needsEmulator(_that.platformName);case PlayOutcome_Conflict():
return conflict(_that.conflict);case PlayOutcome_Error():
return error(_that.error);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  launched,TResult? Function()?  needsDownload,TResult? Function( String platformName)?  needsEmulator,TResult? Function( ConflictInfo conflict)?  conflict,TResult? Function( LaunchError error)?  error,}) {final _that = this;
switch (_that) {
case PlayOutcome_Launched() when launched != null:
return launched();case PlayOutcome_NeedsDownload() when needsDownload != null:
return needsDownload();case PlayOutcome_NeedsEmulator() when needsEmulator != null:
return needsEmulator(_that.platformName);case PlayOutcome_Conflict() when conflict != null:
return conflict(_that.conflict);case PlayOutcome_Error() when error != null:
return error(_that.error);case _:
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
  const PlayOutcome_Error({required this.error}): super._();
  

 final  LaunchError error;

/// Create a copy of PlayOutcome
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PlayOutcome_ErrorCopyWith<PlayOutcome_Error> get copyWith => _$PlayOutcome_ErrorCopyWithImpl<PlayOutcome_Error>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayOutcome_Error&&(identical(other.error, error) || other.error == error));
}


@override
int get hashCode {
    return Object.hash(runtimeType,error);
}

@override
String toString() {
    return 'PlayOutcome.error(error: $error)';
}


}

/// @nodoc
abstract mixin class $PlayOutcome_ErrorCopyWith<$Res> implements $PlayOutcomeCopyWith<$Res> {
  factory $PlayOutcome_ErrorCopyWith(PlayOutcome_Error value, $Res Function(PlayOutcome_Error) _then) = _$PlayOutcome_ErrorCopyWithImpl;
@useResult
$Res call({
 LaunchError error
});


$LaunchErrorCopyWith<$Res> get error;

}
/// @nodoc
class _$PlayOutcome_ErrorCopyWithImpl<$Res>
    implements $PlayOutcome_ErrorCopyWith<$Res> {
  _$PlayOutcome_ErrorCopyWithImpl(this._self, this._then);

  final PlayOutcome_Error _self;
  final $Res Function(PlayOutcome_Error) _then;

/// Create a copy of PlayOutcome
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? error = null,}) {
  return _then(PlayOutcome_Error(
error: null == error ? _self.error : error // ignore: cast_nullable_to_non_nullable
as LaunchError,
  ));
}

/// Create a copy of PlayOutcome
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LaunchErrorCopyWith<$Res> get error {
  
  return $LaunchErrorCopyWith<$Res>(_self.error, (value) {
    return _then(_self.copyWith(error: value));
  });
}
}

// dart format on

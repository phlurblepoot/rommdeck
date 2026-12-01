// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'home.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$HomeEdit {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeEdit);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'HomeEdit()';
}


}

/// @nodoc
class $HomeEditCopyWith<$Res>  {
$HomeEditCopyWith(HomeEdit _, $Res Function(HomeEdit) __);
}


/// Adds pattern-matching-related methods to [HomeEdit].
extension HomeEditPatterns on HomeEdit {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( HomeEdit_Move value)?  move,TResult Function( HomeEdit_Nudge value)?  nudge,TResult Function( HomeEdit_Resize value)?  resize,TResult Function( HomeEdit_Add value)?  add,TResult Function( HomeEdit_Remove value)?  remove,required TResult orElse(),}){
final _that = this;
switch (_that) {
case HomeEdit_Move() when move != null:
return move(_that);case HomeEdit_Nudge() when nudge != null:
return nudge(_that);case HomeEdit_Resize() when resize != null:
return resize(_that);case HomeEdit_Add() when add != null:
return add(_that);case HomeEdit_Remove() when remove != null:
return remove(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( HomeEdit_Move value)  move,required TResult Function( HomeEdit_Nudge value)  nudge,required TResult Function( HomeEdit_Resize value)  resize,required TResult Function( HomeEdit_Add value)  add,required TResult Function( HomeEdit_Remove value)  remove,}){
final _that = this;
switch (_that) {
case HomeEdit_Move():
return move(_that);case HomeEdit_Nudge():
return nudge(_that);case HomeEdit_Resize():
return resize(_that);case HomeEdit_Add():
return add(_that);case HomeEdit_Remove():
return remove(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( HomeEdit_Move value)?  move,TResult? Function( HomeEdit_Nudge value)?  nudge,TResult? Function( HomeEdit_Resize value)?  resize,TResult? Function( HomeEdit_Add value)?  add,TResult? Function( HomeEdit_Remove value)?  remove,}){
final _that = this;
switch (_that) {
case HomeEdit_Move() when move != null:
return move(_that);case HomeEdit_Nudge() when nudge != null:
return nudge(_that);case HomeEdit_Resize() when resize != null:
return resize(_that);case HomeEdit_Add() when add != null:
return add(_that);case HomeEdit_Remove() when remove != null:
return remove(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( String tileId,  int col,  int row)?  move,TResult Function( String tileId,  HomeDirection direction)?  nudge,TResult Function( String tileId,  HomeTileSize size)?  resize,TResult Function( HomeTileRef tile,  HomeCell? near)?  add,TResult Function( String tileId)?  remove,required TResult orElse(),}) {final _that = this;
switch (_that) {
case HomeEdit_Move() when move != null:
return move(_that.tileId,_that.col,_that.row);case HomeEdit_Nudge() when nudge != null:
return nudge(_that.tileId,_that.direction);case HomeEdit_Resize() when resize != null:
return resize(_that.tileId,_that.size);case HomeEdit_Add() when add != null:
return add(_that.tile,_that.near);case HomeEdit_Remove() when remove != null:
return remove(_that.tileId);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( String tileId,  int col,  int row)  move,required TResult Function( String tileId,  HomeDirection direction)  nudge,required TResult Function( String tileId,  HomeTileSize size)  resize,required TResult Function( HomeTileRef tile,  HomeCell? near)  add,required TResult Function( String tileId)  remove,}) {final _that = this;
switch (_that) {
case HomeEdit_Move():
return move(_that.tileId,_that.col,_that.row);case HomeEdit_Nudge():
return nudge(_that.tileId,_that.direction);case HomeEdit_Resize():
return resize(_that.tileId,_that.size);case HomeEdit_Add():
return add(_that.tile,_that.near);case HomeEdit_Remove():
return remove(_that.tileId);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( String tileId,  int col,  int row)?  move,TResult? Function( String tileId,  HomeDirection direction)?  nudge,TResult? Function( String tileId,  HomeTileSize size)?  resize,TResult? Function( HomeTileRef tile,  HomeCell? near)?  add,TResult? Function( String tileId)?  remove,}) {final _that = this;
switch (_that) {
case HomeEdit_Move() when move != null:
return move(_that.tileId,_that.col,_that.row);case HomeEdit_Nudge() when nudge != null:
return nudge(_that.tileId,_that.direction);case HomeEdit_Resize() when resize != null:
return resize(_that.tileId,_that.size);case HomeEdit_Add() when add != null:
return add(_that.tile,_that.near);case HomeEdit_Remove() when remove != null:
return remove(_that.tileId);case _:
  return null;

}
}

}

/// @nodoc


class HomeEdit_Move extends HomeEdit {
  const HomeEdit_Move({required this.tileId, required this.col, required this.row}): super._();
  

 final  String tileId;
 final  int col;
 final  int row;

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeEdit_MoveCopyWith<HomeEdit_Move> get copyWith => _$HomeEdit_MoveCopyWithImpl<HomeEdit_Move>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeEdit_Move&&(identical(other.tileId, tileId) || other.tileId == tileId)&&(identical(other.col, col) || other.col == col)&&(identical(other.row, row) || other.row == row));
}


@override
int get hashCode {
    return Object.hash(runtimeType,tileId,col,row);
}

@override
String toString() {
    return 'HomeEdit.move(tileId: $tileId, col: $col, row: $row)';
}


}

/// @nodoc
abstract mixin class $HomeEdit_MoveCopyWith<$Res> implements $HomeEditCopyWith<$Res> {
  factory $HomeEdit_MoveCopyWith(HomeEdit_Move value, $Res Function(HomeEdit_Move) _then) = _$HomeEdit_MoveCopyWithImpl;
@useResult
$Res call({
 String tileId, int col, int row
});




}
/// @nodoc
class _$HomeEdit_MoveCopyWithImpl<$Res>
    implements $HomeEdit_MoveCopyWith<$Res> {
  _$HomeEdit_MoveCopyWithImpl(this._self, this._then);

  final HomeEdit_Move _self;
  final $Res Function(HomeEdit_Move) _then;

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? tileId = null,Object? col = null,Object? row = null,}) {
  return _then(HomeEdit_Move(
tileId: null == tileId ? _self.tileId : tileId // ignore: cast_nullable_to_non_nullable
as String,col: null == col ? _self.col : col // ignore: cast_nullable_to_non_nullable
as int,row: null == row ? _self.row : row // ignore: cast_nullable_to_non_nullable
as int,
  ));
}


}

/// @nodoc


class HomeEdit_Nudge extends HomeEdit {
  const HomeEdit_Nudge({required this.tileId, required this.direction}): super._();
  

 final  String tileId;
 final  HomeDirection direction;

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeEdit_NudgeCopyWith<HomeEdit_Nudge> get copyWith => _$HomeEdit_NudgeCopyWithImpl<HomeEdit_Nudge>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeEdit_Nudge&&(identical(other.tileId, tileId) || other.tileId == tileId)&&(identical(other.direction, direction) || other.direction == direction));
}


@override
int get hashCode {
    return Object.hash(runtimeType,tileId,direction);
}

@override
String toString() {
    return 'HomeEdit.nudge(tileId: $tileId, direction: $direction)';
}


}

/// @nodoc
abstract mixin class $HomeEdit_NudgeCopyWith<$Res> implements $HomeEditCopyWith<$Res> {
  factory $HomeEdit_NudgeCopyWith(HomeEdit_Nudge value, $Res Function(HomeEdit_Nudge) _then) = _$HomeEdit_NudgeCopyWithImpl;
@useResult
$Res call({
 String tileId, HomeDirection direction
});




}
/// @nodoc
class _$HomeEdit_NudgeCopyWithImpl<$Res>
    implements $HomeEdit_NudgeCopyWith<$Res> {
  _$HomeEdit_NudgeCopyWithImpl(this._self, this._then);

  final HomeEdit_Nudge _self;
  final $Res Function(HomeEdit_Nudge) _then;

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? tileId = null,Object? direction = null,}) {
  return _then(HomeEdit_Nudge(
tileId: null == tileId ? _self.tileId : tileId // ignore: cast_nullable_to_non_nullable
as String,direction: null == direction ? _self.direction : direction // ignore: cast_nullable_to_non_nullable
as HomeDirection,
  ));
}


}

/// @nodoc


class HomeEdit_Resize extends HomeEdit {
  const HomeEdit_Resize({required this.tileId, required this.size}): super._();
  

 final  String tileId;
 final  HomeTileSize size;

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeEdit_ResizeCopyWith<HomeEdit_Resize> get copyWith => _$HomeEdit_ResizeCopyWithImpl<HomeEdit_Resize>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeEdit_Resize&&(identical(other.tileId, tileId) || other.tileId == tileId)&&(identical(other.size, size) || other.size == size));
}


@override
int get hashCode {
    return Object.hash(runtimeType,tileId,size);
}

@override
String toString() {
    return 'HomeEdit.resize(tileId: $tileId, size: $size)';
}


}

/// @nodoc
abstract mixin class $HomeEdit_ResizeCopyWith<$Res> implements $HomeEditCopyWith<$Res> {
  factory $HomeEdit_ResizeCopyWith(HomeEdit_Resize value, $Res Function(HomeEdit_Resize) _then) = _$HomeEdit_ResizeCopyWithImpl;
@useResult
$Res call({
 String tileId, HomeTileSize size
});




}
/// @nodoc
class _$HomeEdit_ResizeCopyWithImpl<$Res>
    implements $HomeEdit_ResizeCopyWith<$Res> {
  _$HomeEdit_ResizeCopyWithImpl(this._self, this._then);

  final HomeEdit_Resize _self;
  final $Res Function(HomeEdit_Resize) _then;

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? tileId = null,Object? size = null,}) {
  return _then(HomeEdit_Resize(
tileId: null == tileId ? _self.tileId : tileId // ignore: cast_nullable_to_non_nullable
as String,size: null == size ? _self.size : size // ignore: cast_nullable_to_non_nullable
as HomeTileSize,
  ));
}


}

/// @nodoc


class HomeEdit_Add extends HomeEdit {
  const HomeEdit_Add({required this.tile, this.near}): super._();
  

 final  HomeTileRef tile;
 final  HomeCell? near;

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeEdit_AddCopyWith<HomeEdit_Add> get copyWith => _$HomeEdit_AddCopyWithImpl<HomeEdit_Add>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeEdit_Add&&(identical(other.tile, tile) || other.tile == tile)&&(identical(other.near, near) || other.near == near));
}


@override
int get hashCode {
    return Object.hash(runtimeType,tile,near);
}

@override
String toString() {
    return 'HomeEdit.add(tile: $tile, near: $near)';
}


}

/// @nodoc
abstract mixin class $HomeEdit_AddCopyWith<$Res> implements $HomeEditCopyWith<$Res> {
  factory $HomeEdit_AddCopyWith(HomeEdit_Add value, $Res Function(HomeEdit_Add) _then) = _$HomeEdit_AddCopyWithImpl;
@useResult
$Res call({
 HomeTileRef tile, HomeCell? near
});


$HomeTileRefCopyWith<$Res> get tile;

}
/// @nodoc
class _$HomeEdit_AddCopyWithImpl<$Res>
    implements $HomeEdit_AddCopyWith<$Res> {
  _$HomeEdit_AddCopyWithImpl(this._self, this._then);

  final HomeEdit_Add _self;
  final $Res Function(HomeEdit_Add) _then;

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? tile = null,Object? near = freezed,}) {
  return _then(HomeEdit_Add(
tile: null == tile ? _self.tile : tile // ignore: cast_nullable_to_non_nullable
as HomeTileRef,near: freezed == near ? _self.near : near // ignore: cast_nullable_to_non_nullable
as HomeCell?,
  ));
}

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$HomeTileRefCopyWith<$Res> get tile {
  
  return $HomeTileRefCopyWith<$Res>(_self.tile, (value) {
    return _then(_self.copyWith(tile: value));
  });
}
}

/// @nodoc


class HomeEdit_Remove extends HomeEdit {
  const HomeEdit_Remove({required this.tileId}): super._();
  

 final  String tileId;

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeEdit_RemoveCopyWith<HomeEdit_Remove> get copyWith => _$HomeEdit_RemoveCopyWithImpl<HomeEdit_Remove>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeEdit_Remove&&(identical(other.tileId, tileId) || other.tileId == tileId));
}


@override
int get hashCode {
    return Object.hash(runtimeType,tileId);
}

@override
String toString() {
    return 'HomeEdit.remove(tileId: $tileId)';
}


}

/// @nodoc
abstract mixin class $HomeEdit_RemoveCopyWith<$Res> implements $HomeEditCopyWith<$Res> {
  factory $HomeEdit_RemoveCopyWith(HomeEdit_Remove value, $Res Function(HomeEdit_Remove) _then) = _$HomeEdit_RemoveCopyWithImpl;
@useResult
$Res call({
 String tileId
});




}
/// @nodoc
class _$HomeEdit_RemoveCopyWithImpl<$Res>
    implements $HomeEdit_RemoveCopyWith<$Res> {
  _$HomeEdit_RemoveCopyWithImpl(this._self, this._then);

  final HomeEdit_Remove _self;
  final $Res Function(HomeEdit_Remove) _then;

/// Create a copy of HomeEdit
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? tileId = null,}) {
  return _then(HomeEdit_Remove(
tileId: null == tileId ? _self.tileId : tileId // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$HomeTileContent {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeTileContent);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'HomeTileContent()';
}


}

/// @nodoc
class $HomeTileContentCopyWith<$Res>  {
$HomeTileContentCopyWith(HomeTileContent _, $Res Function(HomeTileContent) __);
}


/// Adds pattern-matching-related methods to [HomeTileContent].
extension HomeTileContentPatterns on HomeTileContent {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( HomeTileContent_Game value)?  game,TResult Function( HomeTileContent_Folder value)?  folder,TResult Function( HomeTileContent_Widget value)?  widget,required TResult orElse(),}){
final _that = this;
switch (_that) {
case HomeTileContent_Game() when game != null:
return game(_that);case HomeTileContent_Folder() when folder != null:
return folder(_that);case HomeTileContent_Widget() when widget != null:
return widget(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( HomeTileContent_Game value)  game,required TResult Function( HomeTileContent_Folder value)  folder,required TResult Function( HomeTileContent_Widget value)  widget,}){
final _that = this;
switch (_that) {
case HomeTileContent_Game():
return game(_that);case HomeTileContent_Folder():
return folder(_that);case HomeTileContent_Widget():
return widget(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( HomeTileContent_Game value)?  game,TResult? Function( HomeTileContent_Folder value)?  folder,TResult? Function( HomeTileContent_Widget value)?  widget,}){
final _that = this;
switch (_that) {
case HomeTileContent_Game() when game != null:
return game(_that);case HomeTileContent_Folder() when folder != null:
return folder(_that);case HomeTileContent_Widget() when widget != null:
return widget(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( GameTile game)?  game,TResult Function( HomeFolder folder)?  folder,TResult Function( HomeWidget widget)?  widget,required TResult orElse(),}) {final _that = this;
switch (_that) {
case HomeTileContent_Game() when game != null:
return game(_that.game);case HomeTileContent_Folder() when folder != null:
return folder(_that.folder);case HomeTileContent_Widget() when widget != null:
return widget(_that.widget);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( GameTile game)  game,required TResult Function( HomeFolder folder)  folder,required TResult Function( HomeWidget widget)  widget,}) {final _that = this;
switch (_that) {
case HomeTileContent_Game():
return game(_that.game);case HomeTileContent_Folder():
return folder(_that.folder);case HomeTileContent_Widget():
return widget(_that.widget);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( GameTile game)?  game,TResult? Function( HomeFolder folder)?  folder,TResult? Function( HomeWidget widget)?  widget,}) {final _that = this;
switch (_that) {
case HomeTileContent_Game() when game != null:
return game(_that.game);case HomeTileContent_Folder() when folder != null:
return folder(_that.folder);case HomeTileContent_Widget() when widget != null:
return widget(_that.widget);case _:
  return null;

}
}

}

/// @nodoc


class HomeTileContent_Game extends HomeTileContent {
  const HomeTileContent_Game({required this.game}): super._();
  

 final  GameTile game;

/// Create a copy of HomeTileContent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeTileContent_GameCopyWith<HomeTileContent_Game> get copyWith => _$HomeTileContent_GameCopyWithImpl<HomeTileContent_Game>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeTileContent_Game&&(identical(other.game, game) || other.game == game));
}


@override
int get hashCode {
    return Object.hash(runtimeType,game);
}

@override
String toString() {
    return 'HomeTileContent.game(game: $game)';
}


}

/// @nodoc
abstract mixin class $HomeTileContent_GameCopyWith<$Res> implements $HomeTileContentCopyWith<$Res> {
  factory $HomeTileContent_GameCopyWith(HomeTileContent_Game value, $Res Function(HomeTileContent_Game) _then) = _$HomeTileContent_GameCopyWithImpl;
@useResult
$Res call({
 GameTile game
});




}
/// @nodoc
class _$HomeTileContent_GameCopyWithImpl<$Res>
    implements $HomeTileContent_GameCopyWith<$Res> {
  _$HomeTileContent_GameCopyWithImpl(this._self, this._then);

  final HomeTileContent_Game _self;
  final $Res Function(HomeTileContent_Game) _then;

/// Create a copy of HomeTileContent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? game = null,}) {
  return _then(HomeTileContent_Game(
game: null == game ? _self.game : game // ignore: cast_nullable_to_non_nullable
as GameTile,
  ));
}


}

/// @nodoc


class HomeTileContent_Folder extends HomeTileContent {
  const HomeTileContent_Folder({required this.folder}): super._();
  

 final  HomeFolder folder;

/// Create a copy of HomeTileContent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeTileContent_FolderCopyWith<HomeTileContent_Folder> get copyWith => _$HomeTileContent_FolderCopyWithImpl<HomeTileContent_Folder>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeTileContent_Folder&&(identical(other.folder, folder) || other.folder == folder));
}


@override
int get hashCode {
    return Object.hash(runtimeType,folder);
}

@override
String toString() {
    return 'HomeTileContent.folder(folder: $folder)';
}


}

/// @nodoc
abstract mixin class $HomeTileContent_FolderCopyWith<$Res> implements $HomeTileContentCopyWith<$Res> {
  factory $HomeTileContent_FolderCopyWith(HomeTileContent_Folder value, $Res Function(HomeTileContent_Folder) _then) = _$HomeTileContent_FolderCopyWithImpl;
@useResult
$Res call({
 HomeFolder folder
});




}
/// @nodoc
class _$HomeTileContent_FolderCopyWithImpl<$Res>
    implements $HomeTileContent_FolderCopyWith<$Res> {
  _$HomeTileContent_FolderCopyWithImpl(this._self, this._then);

  final HomeTileContent_Folder _self;
  final $Res Function(HomeTileContent_Folder) _then;

/// Create a copy of HomeTileContent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? folder = null,}) {
  return _then(HomeTileContent_Folder(
folder: null == folder ? _self.folder : folder // ignore: cast_nullable_to_non_nullable
as HomeFolder,
  ));
}


}

/// @nodoc


class HomeTileContent_Widget extends HomeTileContent {
  const HomeTileContent_Widget({required this.widget}): super._();
  

 final  HomeWidget widget;

/// Create a copy of HomeTileContent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeTileContent_WidgetCopyWith<HomeTileContent_Widget> get copyWith => _$HomeTileContent_WidgetCopyWithImpl<HomeTileContent_Widget>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeTileContent_Widget&&(identical(other.widget, widget) || other.widget == widget));
}


@override
int get hashCode {
    return Object.hash(runtimeType,widget);
}

@override
String toString() {
    return 'HomeTileContent.widget(widget: $widget)';
}


}

/// @nodoc
abstract mixin class $HomeTileContent_WidgetCopyWith<$Res> implements $HomeTileContentCopyWith<$Res> {
  factory $HomeTileContent_WidgetCopyWith(HomeTileContent_Widget value, $Res Function(HomeTileContent_Widget) _then) = _$HomeTileContent_WidgetCopyWithImpl;
@useResult
$Res call({
 HomeWidget widget
});


$HomeWidgetCopyWith<$Res> get widget;

}
/// @nodoc
class _$HomeTileContent_WidgetCopyWithImpl<$Res>
    implements $HomeTileContent_WidgetCopyWith<$Res> {
  _$HomeTileContent_WidgetCopyWithImpl(this._self, this._then);

  final HomeTileContent_Widget _self;
  final $Res Function(HomeTileContent_Widget) _then;

/// Create a copy of HomeTileContent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? widget = null,}) {
  return _then(HomeTileContent_Widget(
widget: null == widget ? _self.widget : widget // ignore: cast_nullable_to_non_nullable
as HomeWidget,
  ));
}

/// Create a copy of HomeTileContent
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$HomeWidgetCopyWith<$Res> get widget {
  
  return $HomeWidgetCopyWith<$Res>(_self.widget, (value) {
    return _then(_self.copyWith(widget: value));
  });
}
}

/// @nodoc
mixin _$HomeTileRef {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeTileRef);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'HomeTileRef()';
}


}

/// @nodoc
class $HomeTileRefCopyWith<$Res>  {
$HomeTileRefCopyWith(HomeTileRef _, $Res Function(HomeTileRef) __);
}


/// Adds pattern-matching-related methods to [HomeTileRef].
extension HomeTileRefPatterns on HomeTileRef {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( HomeTileRef_Game value)?  game,TResult Function( HomeTileRef_Platform value)?  platform,TResult Function( HomeTileRef_Collection value)?  collection,TResult Function( HomeTileRef_SmartFolder value)?  smartFolder,TResult Function( HomeTileRef_Widget value)?  widget,required TResult orElse(),}){
final _that = this;
switch (_that) {
case HomeTileRef_Game() when game != null:
return game(_that);case HomeTileRef_Platform() when platform != null:
return platform(_that);case HomeTileRef_Collection() when collection != null:
return collection(_that);case HomeTileRef_SmartFolder() when smartFolder != null:
return smartFolder(_that);case HomeTileRef_Widget() when widget != null:
return widget(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( HomeTileRef_Game value)  game,required TResult Function( HomeTileRef_Platform value)  platform,required TResult Function( HomeTileRef_Collection value)  collection,required TResult Function( HomeTileRef_SmartFolder value)  smartFolder,required TResult Function( HomeTileRef_Widget value)  widget,}){
final _that = this;
switch (_that) {
case HomeTileRef_Game():
return game(_that);case HomeTileRef_Platform():
return platform(_that);case HomeTileRef_Collection():
return collection(_that);case HomeTileRef_SmartFolder():
return smartFolder(_that);case HomeTileRef_Widget():
return widget(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( HomeTileRef_Game value)?  game,TResult? Function( HomeTileRef_Platform value)?  platform,TResult? Function( HomeTileRef_Collection value)?  collection,TResult? Function( HomeTileRef_SmartFolder value)?  smartFolder,TResult? Function( HomeTileRef_Widget value)?  widget,}){
final _that = this;
switch (_that) {
case HomeTileRef_Game() when game != null:
return game(_that);case HomeTileRef_Platform() when platform != null:
return platform(_that);case HomeTileRef_Collection() when collection != null:
return collection(_that);case HomeTileRef_SmartFolder() when smartFolder != null:
return smartFolder(_that);case HomeTileRef_Widget() when widget != null:
return widget(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( PlatformInt64 gameId)?  game,TResult Function( PlatformInt64 platformId)?  platform,TResult Function( PlatformInt64 collectionId,  bool smart)?  collection,TResult Function( HomeSmartFolder folder)?  smartFolder,TResult Function( HomeWidgetKind widget)?  widget,required TResult orElse(),}) {final _that = this;
switch (_that) {
case HomeTileRef_Game() when game != null:
return game(_that.gameId);case HomeTileRef_Platform() when platform != null:
return platform(_that.platformId);case HomeTileRef_Collection() when collection != null:
return collection(_that.collectionId,_that.smart);case HomeTileRef_SmartFolder() when smartFolder != null:
return smartFolder(_that.folder);case HomeTileRef_Widget() when widget != null:
return widget(_that.widget);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( PlatformInt64 gameId)  game,required TResult Function( PlatformInt64 platformId)  platform,required TResult Function( PlatformInt64 collectionId,  bool smart)  collection,required TResult Function( HomeSmartFolder folder)  smartFolder,required TResult Function( HomeWidgetKind widget)  widget,}) {final _that = this;
switch (_that) {
case HomeTileRef_Game():
return game(_that.gameId);case HomeTileRef_Platform():
return platform(_that.platformId);case HomeTileRef_Collection():
return collection(_that.collectionId,_that.smart);case HomeTileRef_SmartFolder():
return smartFolder(_that.folder);case HomeTileRef_Widget():
return widget(_that.widget);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( PlatformInt64 gameId)?  game,TResult? Function( PlatformInt64 platformId)?  platform,TResult? Function( PlatformInt64 collectionId,  bool smart)?  collection,TResult? Function( HomeSmartFolder folder)?  smartFolder,TResult? Function( HomeWidgetKind widget)?  widget,}) {final _that = this;
switch (_that) {
case HomeTileRef_Game() when game != null:
return game(_that.gameId);case HomeTileRef_Platform() when platform != null:
return platform(_that.platformId);case HomeTileRef_Collection() when collection != null:
return collection(_that.collectionId,_that.smart);case HomeTileRef_SmartFolder() when smartFolder != null:
return smartFolder(_that.folder);case HomeTileRef_Widget() when widget != null:
return widget(_that.widget);case _:
  return null;

}
}

}

/// @nodoc


class HomeTileRef_Game extends HomeTileRef {
  const HomeTileRef_Game({required this.gameId}): super._();
  

 final  PlatformInt64 gameId;

/// Create a copy of HomeTileRef
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeTileRef_GameCopyWith<HomeTileRef_Game> get copyWith => _$HomeTileRef_GameCopyWithImpl<HomeTileRef_Game>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeTileRef_Game&&(identical(other.gameId, gameId) || other.gameId == gameId));
}


@override
int get hashCode {
    return Object.hash(runtimeType,gameId);
}

@override
String toString() {
    return 'HomeTileRef.game(gameId: $gameId)';
}


}

/// @nodoc
abstract mixin class $HomeTileRef_GameCopyWith<$Res> implements $HomeTileRefCopyWith<$Res> {
  factory $HomeTileRef_GameCopyWith(HomeTileRef_Game value, $Res Function(HomeTileRef_Game) _then) = _$HomeTileRef_GameCopyWithImpl;
@useResult
$Res call({
 PlatformInt64 gameId
});




}
/// @nodoc
class _$HomeTileRef_GameCopyWithImpl<$Res>
    implements $HomeTileRef_GameCopyWith<$Res> {
  _$HomeTileRef_GameCopyWithImpl(this._self, this._then);

  final HomeTileRef_Game _self;
  final $Res Function(HomeTileRef_Game) _then;

/// Create a copy of HomeTileRef
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? gameId = null,}) {
  return _then(HomeTileRef_Game(
gameId: null == gameId ? _self.gameId : gameId // ignore: cast_nullable_to_non_nullable
as PlatformInt64,
  ));
}


}

/// @nodoc


class HomeTileRef_Platform extends HomeTileRef {
  const HomeTileRef_Platform({required this.platformId}): super._();
  

 final  PlatformInt64 platformId;

/// Create a copy of HomeTileRef
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeTileRef_PlatformCopyWith<HomeTileRef_Platform> get copyWith => _$HomeTileRef_PlatformCopyWithImpl<HomeTileRef_Platform>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeTileRef_Platform&&(identical(other.platformId, platformId) || other.platformId == platformId));
}


@override
int get hashCode {
    return Object.hash(runtimeType,platformId);
}

@override
String toString() {
    return 'HomeTileRef.platform(platformId: $platformId)';
}


}

/// @nodoc
abstract mixin class $HomeTileRef_PlatformCopyWith<$Res> implements $HomeTileRefCopyWith<$Res> {
  factory $HomeTileRef_PlatformCopyWith(HomeTileRef_Platform value, $Res Function(HomeTileRef_Platform) _then) = _$HomeTileRef_PlatformCopyWithImpl;
@useResult
$Res call({
 PlatformInt64 platformId
});




}
/// @nodoc
class _$HomeTileRef_PlatformCopyWithImpl<$Res>
    implements $HomeTileRef_PlatformCopyWith<$Res> {
  _$HomeTileRef_PlatformCopyWithImpl(this._self, this._then);

  final HomeTileRef_Platform _self;
  final $Res Function(HomeTileRef_Platform) _then;

/// Create a copy of HomeTileRef
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? platformId = null,}) {
  return _then(HomeTileRef_Platform(
platformId: null == platformId ? _self.platformId : platformId // ignore: cast_nullable_to_non_nullable
as PlatformInt64,
  ));
}


}

/// @nodoc


class HomeTileRef_Collection extends HomeTileRef {
  const HomeTileRef_Collection({required this.collectionId, required this.smart}): super._();
  

 final  PlatformInt64 collectionId;
 final  bool smart;

/// Create a copy of HomeTileRef
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeTileRef_CollectionCopyWith<HomeTileRef_Collection> get copyWith => _$HomeTileRef_CollectionCopyWithImpl<HomeTileRef_Collection>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeTileRef_Collection&&(identical(other.collectionId, collectionId) || other.collectionId == collectionId)&&(identical(other.smart, smart) || other.smart == smart));
}


@override
int get hashCode {
    return Object.hash(runtimeType,collectionId,smart);
}

@override
String toString() {
    return 'HomeTileRef.collection(collectionId: $collectionId, smart: $smart)';
}


}

/// @nodoc
abstract mixin class $HomeTileRef_CollectionCopyWith<$Res> implements $HomeTileRefCopyWith<$Res> {
  factory $HomeTileRef_CollectionCopyWith(HomeTileRef_Collection value, $Res Function(HomeTileRef_Collection) _then) = _$HomeTileRef_CollectionCopyWithImpl;
@useResult
$Res call({
 PlatformInt64 collectionId, bool smart
});




}
/// @nodoc
class _$HomeTileRef_CollectionCopyWithImpl<$Res>
    implements $HomeTileRef_CollectionCopyWith<$Res> {
  _$HomeTileRef_CollectionCopyWithImpl(this._self, this._then);

  final HomeTileRef_Collection _self;
  final $Res Function(HomeTileRef_Collection) _then;

/// Create a copy of HomeTileRef
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? collectionId = null,Object? smart = null,}) {
  return _then(HomeTileRef_Collection(
collectionId: null == collectionId ? _self.collectionId : collectionId // ignore: cast_nullable_to_non_nullable
as PlatformInt64,smart: null == smart ? _self.smart : smart // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc


class HomeTileRef_SmartFolder extends HomeTileRef {
  const HomeTileRef_SmartFolder({required this.folder}): super._();
  

 final  HomeSmartFolder folder;

/// Create a copy of HomeTileRef
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeTileRef_SmartFolderCopyWith<HomeTileRef_SmartFolder> get copyWith => _$HomeTileRef_SmartFolderCopyWithImpl<HomeTileRef_SmartFolder>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeTileRef_SmartFolder&&(identical(other.folder, folder) || other.folder == folder));
}


@override
int get hashCode {
    return Object.hash(runtimeType,folder);
}

@override
String toString() {
    return 'HomeTileRef.smartFolder(folder: $folder)';
}


}

/// @nodoc
abstract mixin class $HomeTileRef_SmartFolderCopyWith<$Res> implements $HomeTileRefCopyWith<$Res> {
  factory $HomeTileRef_SmartFolderCopyWith(HomeTileRef_SmartFolder value, $Res Function(HomeTileRef_SmartFolder) _then) = _$HomeTileRef_SmartFolderCopyWithImpl;
@useResult
$Res call({
 HomeSmartFolder folder
});




}
/// @nodoc
class _$HomeTileRef_SmartFolderCopyWithImpl<$Res>
    implements $HomeTileRef_SmartFolderCopyWith<$Res> {
  _$HomeTileRef_SmartFolderCopyWithImpl(this._self, this._then);

  final HomeTileRef_SmartFolder _self;
  final $Res Function(HomeTileRef_SmartFolder) _then;

/// Create a copy of HomeTileRef
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? folder = null,}) {
  return _then(HomeTileRef_SmartFolder(
folder: null == folder ? _self.folder : folder // ignore: cast_nullable_to_non_nullable
as HomeSmartFolder,
  ));
}


}

/// @nodoc


class HomeTileRef_Widget extends HomeTileRef {
  const HomeTileRef_Widget({required this.widget}): super._();
  

 final  HomeWidgetKind widget;

/// Create a copy of HomeTileRef
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeTileRef_WidgetCopyWith<HomeTileRef_Widget> get copyWith => _$HomeTileRef_WidgetCopyWithImpl<HomeTileRef_Widget>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeTileRef_Widget&&(identical(other.widget, widget) || other.widget == widget));
}


@override
int get hashCode {
    return Object.hash(runtimeType,widget);
}

@override
String toString() {
    return 'HomeTileRef.widget(widget: $widget)';
}


}

/// @nodoc
abstract mixin class $HomeTileRef_WidgetCopyWith<$Res> implements $HomeTileRefCopyWith<$Res> {
  factory $HomeTileRef_WidgetCopyWith(HomeTileRef_Widget value, $Res Function(HomeTileRef_Widget) _then) = _$HomeTileRef_WidgetCopyWithImpl;
@useResult
$Res call({
 HomeWidgetKind widget
});




}
/// @nodoc
class _$HomeTileRef_WidgetCopyWithImpl<$Res>
    implements $HomeTileRef_WidgetCopyWith<$Res> {
  _$HomeTileRef_WidgetCopyWithImpl(this._self, this._then);

  final HomeTileRef_Widget _self;
  final $Res Function(HomeTileRef_Widget) _then;

/// Create a copy of HomeTileRef
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? widget = null,}) {
  return _then(HomeTileRef_Widget(
widget: null == widget ? _self.widget : widget // ignore: cast_nullable_to_non_nullable
as HomeWidgetKind,
  ));
}


}

/// @nodoc
mixin _$HomeWidget {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeWidget);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'HomeWidget()';
}


}

/// @nodoc
class $HomeWidgetCopyWith<$Res>  {
$HomeWidgetCopyWith(HomeWidget _, $Res Function(HomeWidget) __);
}


/// Adds pattern-matching-related methods to [HomeWidget].
extension HomeWidgetPatterns on HomeWidget {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( HomeWidget_ContinuePlaying value)?  continuePlaying,TResult Function( HomeWidget_RecentlyPlayed value)?  recentlyPlayed,TResult Function( HomeWidget_Downloads value)?  downloads,TResult Function( HomeWidget_SyncStatus value)?  syncStatus,TResult Function( HomeWidget_Clock value)?  clock,TResult Function( HomeWidget_RommStats value)?  rommStats,required TResult orElse(),}){
final _that = this;
switch (_that) {
case HomeWidget_ContinuePlaying() when continuePlaying != null:
return continuePlaying(_that);case HomeWidget_RecentlyPlayed() when recentlyPlayed != null:
return recentlyPlayed(_that);case HomeWidget_Downloads() when downloads != null:
return downloads(_that);case HomeWidget_SyncStatus() when syncStatus != null:
return syncStatus(_that);case HomeWidget_Clock() when clock != null:
return clock(_that);case HomeWidget_RommStats() when rommStats != null:
return rommStats(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( HomeWidget_ContinuePlaying value)  continuePlaying,required TResult Function( HomeWidget_RecentlyPlayed value)  recentlyPlayed,required TResult Function( HomeWidget_Downloads value)  downloads,required TResult Function( HomeWidget_SyncStatus value)  syncStatus,required TResult Function( HomeWidget_Clock value)  clock,required TResult Function( HomeWidget_RommStats value)  rommStats,}){
final _that = this;
switch (_that) {
case HomeWidget_ContinuePlaying():
return continuePlaying(_that);case HomeWidget_RecentlyPlayed():
return recentlyPlayed(_that);case HomeWidget_Downloads():
return downloads(_that);case HomeWidget_SyncStatus():
return syncStatus(_that);case HomeWidget_Clock():
return clock(_that);case HomeWidget_RommStats():
return rommStats(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( HomeWidget_ContinuePlaying value)?  continuePlaying,TResult? Function( HomeWidget_RecentlyPlayed value)?  recentlyPlayed,TResult? Function( HomeWidget_Downloads value)?  downloads,TResult? Function( HomeWidget_SyncStatus value)?  syncStatus,TResult? Function( HomeWidget_Clock value)?  clock,TResult? Function( HomeWidget_RommStats value)?  rommStats,}){
final _that = this;
switch (_that) {
case HomeWidget_ContinuePlaying() when continuePlaying != null:
return continuePlaying(_that);case HomeWidget_RecentlyPlayed() when recentlyPlayed != null:
return recentlyPlayed(_that);case HomeWidget_Downloads() when downloads != null:
return downloads(_that);case HomeWidget_SyncStatus() when syncStatus != null:
return syncStatus(_that);case HomeWidget_Clock() when clock != null:
return clock(_that);case HomeWidget_RommStats() when rommStats != null:
return rommStats(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( GameTile? game)?  continuePlaying,TResult Function( List<GameTile> games,  LibraryQuery query)?  recentlyPlayed,TResult Function( int active,  DownloadItem? current)?  downloads,TResult Function( bool online,  int waiting,  int conflicts)?  syncStatus,TResult Function()?  clock,TResult Function( int games,  int platforms,  int collections,  int installed,  String? serverVersion)?  rommStats,required TResult orElse(),}) {final _that = this;
switch (_that) {
case HomeWidget_ContinuePlaying() when continuePlaying != null:
return continuePlaying(_that.game);case HomeWidget_RecentlyPlayed() when recentlyPlayed != null:
return recentlyPlayed(_that.games,_that.query);case HomeWidget_Downloads() when downloads != null:
return downloads(_that.active,_that.current);case HomeWidget_SyncStatus() when syncStatus != null:
return syncStatus(_that.online,_that.waiting,_that.conflicts);case HomeWidget_Clock() when clock != null:
return clock();case HomeWidget_RommStats() when rommStats != null:
return rommStats(_that.games,_that.platforms,_that.collections,_that.installed,_that.serverVersion);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( GameTile? game)  continuePlaying,required TResult Function( List<GameTile> games,  LibraryQuery query)  recentlyPlayed,required TResult Function( int active,  DownloadItem? current)  downloads,required TResult Function( bool online,  int waiting,  int conflicts)  syncStatus,required TResult Function()  clock,required TResult Function( int games,  int platforms,  int collections,  int installed,  String? serverVersion)  rommStats,}) {final _that = this;
switch (_that) {
case HomeWidget_ContinuePlaying():
return continuePlaying(_that.game);case HomeWidget_RecentlyPlayed():
return recentlyPlayed(_that.games,_that.query);case HomeWidget_Downloads():
return downloads(_that.active,_that.current);case HomeWidget_SyncStatus():
return syncStatus(_that.online,_that.waiting,_that.conflicts);case HomeWidget_Clock():
return clock();case HomeWidget_RommStats():
return rommStats(_that.games,_that.platforms,_that.collections,_that.installed,_that.serverVersion);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( GameTile? game)?  continuePlaying,TResult? Function( List<GameTile> games,  LibraryQuery query)?  recentlyPlayed,TResult? Function( int active,  DownloadItem? current)?  downloads,TResult? Function( bool online,  int waiting,  int conflicts)?  syncStatus,TResult? Function()?  clock,TResult? Function( int games,  int platforms,  int collections,  int installed,  String? serverVersion)?  rommStats,}) {final _that = this;
switch (_that) {
case HomeWidget_ContinuePlaying() when continuePlaying != null:
return continuePlaying(_that.game);case HomeWidget_RecentlyPlayed() when recentlyPlayed != null:
return recentlyPlayed(_that.games,_that.query);case HomeWidget_Downloads() when downloads != null:
return downloads(_that.active,_that.current);case HomeWidget_SyncStatus() when syncStatus != null:
return syncStatus(_that.online,_that.waiting,_that.conflicts);case HomeWidget_Clock() when clock != null:
return clock();case HomeWidget_RommStats() when rommStats != null:
return rommStats(_that.games,_that.platforms,_that.collections,_that.installed,_that.serverVersion);case _:
  return null;

}
}

}

/// @nodoc


class HomeWidget_ContinuePlaying extends HomeWidget {
  const HomeWidget_ContinuePlaying({this.game}): super._();
  

 final  GameTile? game;

/// Create a copy of HomeWidget
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeWidget_ContinuePlayingCopyWith<HomeWidget_ContinuePlaying> get copyWith => _$HomeWidget_ContinuePlayingCopyWithImpl<HomeWidget_ContinuePlaying>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeWidget_ContinuePlaying&&(identical(other.game, game) || other.game == game));
}


@override
int get hashCode {
    return Object.hash(runtimeType,game);
}

@override
String toString() {
    return 'HomeWidget.continuePlaying(game: $game)';
}


}

/// @nodoc
abstract mixin class $HomeWidget_ContinuePlayingCopyWith<$Res> implements $HomeWidgetCopyWith<$Res> {
  factory $HomeWidget_ContinuePlayingCopyWith(HomeWidget_ContinuePlaying value, $Res Function(HomeWidget_ContinuePlaying) _then) = _$HomeWidget_ContinuePlayingCopyWithImpl;
@useResult
$Res call({
 GameTile? game
});




}
/// @nodoc
class _$HomeWidget_ContinuePlayingCopyWithImpl<$Res>
    implements $HomeWidget_ContinuePlayingCopyWith<$Res> {
  _$HomeWidget_ContinuePlayingCopyWithImpl(this._self, this._then);

  final HomeWidget_ContinuePlaying _self;
  final $Res Function(HomeWidget_ContinuePlaying) _then;

/// Create a copy of HomeWidget
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? game = freezed,}) {
  return _then(HomeWidget_ContinuePlaying(
game: freezed == game ? _self.game : game // ignore: cast_nullable_to_non_nullable
as GameTile?,
  ));
}


}

/// @nodoc


class HomeWidget_RecentlyPlayed extends HomeWidget {
  const HomeWidget_RecentlyPlayed({required  List<GameTile> games, required this.query}): _games = games,super._();
  

 final  List<GameTile> _games;
 List<GameTile> get games {
  if (_games is EqualUnmodifiableListView) return _games;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_games);
}

/// The Library page it opens.
 final  LibraryQuery query;

/// Create a copy of HomeWidget
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeWidget_RecentlyPlayedCopyWith<HomeWidget_RecentlyPlayed> get copyWith => _$HomeWidget_RecentlyPlayedCopyWithImpl<HomeWidget_RecentlyPlayed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeWidget_RecentlyPlayed&&const DeepCollectionEquality().equals(other.games, _games)&&(identical(other.query, query) || other.query == query));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(_games),query);
}

@override
String toString() {
    return 'HomeWidget.recentlyPlayed(games: $games, query: $query)';
}


}

/// @nodoc
abstract mixin class $HomeWidget_RecentlyPlayedCopyWith<$Res> implements $HomeWidgetCopyWith<$Res> {
  factory $HomeWidget_RecentlyPlayedCopyWith(HomeWidget_RecentlyPlayed value, $Res Function(HomeWidget_RecentlyPlayed) _then) = _$HomeWidget_RecentlyPlayedCopyWithImpl;
@useResult
$Res call({
 List<GameTile> games, LibraryQuery query
});




}
/// @nodoc
class _$HomeWidget_RecentlyPlayedCopyWithImpl<$Res>
    implements $HomeWidget_RecentlyPlayedCopyWith<$Res> {
  _$HomeWidget_RecentlyPlayedCopyWithImpl(this._self, this._then);

  final HomeWidget_RecentlyPlayed _self;
  final $Res Function(HomeWidget_RecentlyPlayed) _then;

/// Create a copy of HomeWidget
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? games = null,Object? query = null,}) {
  return _then(HomeWidget_RecentlyPlayed(
games: null == games ? _self._games : games // ignore: cast_nullable_to_non_nullable
as List<GameTile>,query: null == query ? _self.query : query // ignore: cast_nullable_to_non_nullable
as LibraryQuery,
  ));
}


}

/// @nodoc


class HomeWidget_Downloads extends HomeWidget {
  const HomeWidget_Downloads({required this.active, this.current}): super._();
  

 final  int active;
 final  DownloadItem? current;

/// Create a copy of HomeWidget
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeWidget_DownloadsCopyWith<HomeWidget_Downloads> get copyWith => _$HomeWidget_DownloadsCopyWithImpl<HomeWidget_Downloads>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeWidget_Downloads&&(identical(other.active, active) || other.active == active)&&(identical(other.current, current) || other.current == current));
}


@override
int get hashCode {
    return Object.hash(runtimeType,active,current);
}

@override
String toString() {
    return 'HomeWidget.downloads(active: $active, current: $current)';
}


}

/// @nodoc
abstract mixin class $HomeWidget_DownloadsCopyWith<$Res> implements $HomeWidgetCopyWith<$Res> {
  factory $HomeWidget_DownloadsCopyWith(HomeWidget_Downloads value, $Res Function(HomeWidget_Downloads) _then) = _$HomeWidget_DownloadsCopyWithImpl;
@useResult
$Res call({
 int active, DownloadItem? current
});




}
/// @nodoc
class _$HomeWidget_DownloadsCopyWithImpl<$Res>
    implements $HomeWidget_DownloadsCopyWith<$Res> {
  _$HomeWidget_DownloadsCopyWithImpl(this._self, this._then);

  final HomeWidget_Downloads _self;
  final $Res Function(HomeWidget_Downloads) _then;

/// Create a copy of HomeWidget
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? active = null,Object? current = freezed,}) {
  return _then(HomeWidget_Downloads(
active: null == active ? _self.active : active // ignore: cast_nullable_to_non_nullable
as int,current: freezed == current ? _self.current : current // ignore: cast_nullable_to_non_nullable
as DownloadItem?,
  ));
}


}

/// @nodoc


class HomeWidget_SyncStatus extends HomeWidget {
  const HomeWidget_SyncStatus({required this.online, required this.waiting, required this.conflicts}): super._();
  

 final  bool online;
/// Games with saves waiting to sync.
 final  int waiting;
/// Games with an open save conflict.
 final  int conflicts;

/// Create a copy of HomeWidget
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeWidget_SyncStatusCopyWith<HomeWidget_SyncStatus> get copyWith => _$HomeWidget_SyncStatusCopyWithImpl<HomeWidget_SyncStatus>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeWidget_SyncStatus&&(identical(other.online, online) || other.online == online)&&(identical(other.waiting, waiting) || other.waiting == waiting)&&(identical(other.conflicts, conflicts) || other.conflicts == conflicts));
}


@override
int get hashCode {
    return Object.hash(runtimeType,online,waiting,conflicts);
}

@override
String toString() {
    return 'HomeWidget.syncStatus(online: $online, waiting: $waiting, conflicts: $conflicts)';
}


}

/// @nodoc
abstract mixin class $HomeWidget_SyncStatusCopyWith<$Res> implements $HomeWidgetCopyWith<$Res> {
  factory $HomeWidget_SyncStatusCopyWith(HomeWidget_SyncStatus value, $Res Function(HomeWidget_SyncStatus) _then) = _$HomeWidget_SyncStatusCopyWithImpl;
@useResult
$Res call({
 bool online, int waiting, int conflicts
});




}
/// @nodoc
class _$HomeWidget_SyncStatusCopyWithImpl<$Res>
    implements $HomeWidget_SyncStatusCopyWith<$Res> {
  _$HomeWidget_SyncStatusCopyWithImpl(this._self, this._then);

  final HomeWidget_SyncStatus _self;
  final $Res Function(HomeWidget_SyncStatus) _then;

/// Create a copy of HomeWidget
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? online = null,Object? waiting = null,Object? conflicts = null,}) {
  return _then(HomeWidget_SyncStatus(
online: null == online ? _self.online : online // ignore: cast_nullable_to_non_nullable
as bool,waiting: null == waiting ? _self.waiting : waiting // ignore: cast_nullable_to_non_nullable
as int,conflicts: null == conflicts ? _self.conflicts : conflicts // ignore: cast_nullable_to_non_nullable
as int,
  ));
}


}

/// @nodoc


class HomeWidget_Clock extends HomeWidget {
  const HomeWidget_Clock(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeWidget_Clock);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'HomeWidget.clock()';
}


}




/// @nodoc


class HomeWidget_RommStats extends HomeWidget {
  const HomeWidget_RommStats({required this.games, required this.platforms, required this.collections, required this.installed, this.serverVersion}): super._();
  

 final  int games;
 final  int platforms;
 final  int collections;
 final  int installed;
 final  String? serverVersion;

/// Create a copy of HomeWidget
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HomeWidget_RommStatsCopyWith<HomeWidget_RommStats> get copyWith => _$HomeWidget_RommStatsCopyWithImpl<HomeWidget_RommStats>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is HomeWidget_RommStats&&(identical(other.games, games) || other.games == games)&&(identical(other.platforms, platforms) || other.platforms == platforms)&&(identical(other.collections, collections) || other.collections == collections)&&(identical(other.installed, installed) || other.installed == installed)&&(identical(other.serverVersion, serverVersion) || other.serverVersion == serverVersion));
}


@override
int get hashCode {
    return Object.hash(runtimeType,games,platforms,collections,installed,serverVersion);
}

@override
String toString() {
    return 'HomeWidget.rommStats(games: $games, platforms: $platforms, collections: $collections, installed: $installed, serverVersion: $serverVersion)';
}


}

/// @nodoc
abstract mixin class $HomeWidget_RommStatsCopyWith<$Res> implements $HomeWidgetCopyWith<$Res> {
  factory $HomeWidget_RommStatsCopyWith(HomeWidget_RommStats value, $Res Function(HomeWidget_RommStats) _then) = _$HomeWidget_RommStatsCopyWithImpl;
@useResult
$Res call({
 int games, int platforms, int collections, int installed, String? serverVersion
});




}
/// @nodoc
class _$HomeWidget_RommStatsCopyWithImpl<$Res>
    implements $HomeWidget_RommStatsCopyWith<$Res> {
  _$HomeWidget_RommStatsCopyWithImpl(this._self, this._then);

  final HomeWidget_RommStats _self;
  final $Res Function(HomeWidget_RommStats) _then;

/// Create a copy of HomeWidget
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? games = null,Object? platforms = null,Object? collections = null,Object? installed = null,Object? serverVersion = freezed,}) {
  return _then(HomeWidget_RommStats(
games: null == games ? _self.games : games // ignore: cast_nullable_to_non_nullable
as int,platforms: null == platforms ? _self.platforms : platforms // ignore: cast_nullable_to_non_nullable
as int,collections: null == collections ? _self.collections : collections // ignore: cast_nullable_to_non_nullable
as int,installed: null == installed ? _self.installed : installed // ignore: cast_nullable_to_non_nullable
as int,serverVersion: freezed == serverVersion ? _self.serverVersion : serverVersion // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on

/// Display formatting. Pure functions, no business rules. Words, units and
/// date patterns come from the ARB messages (design 05 §5.10); numbers and
/// month names follow the language shown.
library;

import 'package:intl/intl.dart';

import '../l10n/l10n.dart';

String formatBytes(AppLocalizations l, BigInt bytes) =>
    formatBytesInt(l, bytes.toInt());

String formatBytesInt(AppLocalizations l, int bytes) {
  const units = ['b', 'kb', 'mb', 'gb', 'tb'];
  var value = bytes.toDouble();
  var unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  final digits = unit == 0 || value >= 100 ? 0 : (value >= 10 ? 1 : 2);
  final number = NumberFormat.decimalPatternDigits(
    locale: l.localeName,
    decimalDigits: digits,
  )..turnOffGrouping();
  return l.formatFileSize(number.format(value), units[unit]);
}

/// A download's speed: "3.2 MB/s".
String formatRate(AppLocalizations l, BigInt bytesPerSec) =>
    l.formatTransferRate(formatBytes(l, bytesPerSec));

/// A download's time left: "Less than a minute", "12 min", "1 h 05 min".
String formatTimeLeft(AppLocalizations l, BigInt seconds) {
  final s = seconds.toInt();
  if (s < 60) return l.formatTimeLeftUnderMinute;
  final minutes = (s / 60).ceil();
  final h = minutes ~/ 60;
  final m = minutes % 60;
  if (h == 0) return l.formatMinutes('$m');
  return l.formatHoursMinutes('$h', m.toString().padLeft(2, '0'));
}

/// "1 h 05 min", "42 min", "Not played yet".
String formatPlaytime(AppLocalizations l, int? minutes) {
  if (minutes == null) return l.formatUnknown;
  if (minutes <= 0) return l.formatNotPlayedYet;
  final h = minutes ~/ 60;
  final m = minutes % 60;
  if (h == 0) return l.formatMinutes('$m');
  return m == 0
      ? l.formatHours('$h')
      : l.formatHoursMinutes('$h', m.toString().padLeft(2, '0'));
}

/// A date in the language's pattern ("29 Nov 2026").
String formatDate(AppLocalizations l, DateTime t) =>
    DateFormat(l.formatDatePattern, l.localeName).format(t);

/// A month in the language's pattern ("Nov 2026").
String formatMonth(AppLocalizations l, DateTime t) =>
    DateFormat(l.formatMonthPattern, l.localeName).format(t);

/// "29 Nov 2026, 22:45" in local time, from an ISO-8601 string.
String formatDateTime(AppLocalizations l, String? iso) {
  if (iso == null) return l.formatUnknown;
  final t = DateTime.tryParse(iso)?.toLocal();
  if (t == null) return iso;
  return l.formatDateAndTime(formatDate(l, t), formatClock(l, t));
}

/// How long ago, in whole days.
enum _Ago { today, yesterday, days, date }

(_Ago, int, DateTime)? _ago(String iso, DateTime? now) {
  final t = DateTime.tryParse(iso)?.toLocal();
  if (t == null) return null;
  final today = (now ?? DateTime.now());
  final d0 = DateTime(today.year, today.month, today.day);
  final d1 = DateTime(t.year, t.month, t.day);
  final days = d0.difference(d1).inDays;
  if (days <= 0) return (_Ago.today, 0, t);
  if (days == 1) return (_Ago.yesterday, 1, t);
  if (days < 7) return (_Ago.days, days, t);
  return (_Ago.date, days, t);
}

/// "Today", "Yesterday", "3 days ago", or a date.
String formatRelative(AppLocalizations l, String? iso, {DateTime? now}) {
  if (iso == null) return l.formatNever;
  final ago = _ago(iso, now);
  if (ago == null) return iso;
  return switch (ago) {
    (_Ago.today, _, _) => l.formatToday,
    (_Ago.yesterday, _, _) => l.formatYesterday,
    (_Ago.days, final days, _) => l.formatDaysAgo(days),
    (_Ago.date, _, final t) => formatDate(l, t),
  };
}

/// [formatRelative] inside a sentence: "today", "3 days ago", "on 11 Nov
/// 2026" ("Played today", "Installed on 11 Nov 2026").
String formatWhen(AppLocalizations l, String? iso, {DateTime? now}) {
  if (iso == null) return l.formatNeverInSentence;
  final ago = _ago(iso, now);
  if (ago == null) return iso;
  return switch (ago) {
    (_Ago.today, _, _) => l.formatTodayInSentence,
    (_Ago.yesterday, _, _) => l.formatYesterdayInSentence,
    (_Ago.days, final days, _) => l.formatDaysAgo(days),
    (_Ago.date, _, final t) => l.formatOnDate(formatDate(l, t)),
  };
}

/// The time of day in the language's pattern ("22:45").
String formatClock(AppLocalizations l, DateTime t) =>
    DateFormat(l.formatTimePattern, l.localeName).format(t);

/// A short platform tag for tiles, from the RomM slug. Platform names are
/// proper names, the same in every language (RomM sends the full names).
String platformTag(String slug) => switch (slug) {
  'nes' => 'NES',
  'snes' => 'SNES',
  'gb' => 'GB',
  'gbc' => 'GBC',
  'gba' => 'GBA',
  'n64' => 'N64',
  'nds' => 'DS',
  'genesis' => 'MD',
  'psx' => 'PS1',
  _ => slug.toUpperCase(),
};

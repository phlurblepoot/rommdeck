/// Display formatting. Pure functions, no business rules.
library;

String formatBytes(BigInt bytes) => formatBytesInt(bytes.toInt());

String formatBytesInt(int bytes) {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  var value = bytes.toDouble();
  var unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  final digits = unit == 0 || value >= 100 ? 0 : (value >= 10 ? 1 : 2);
  return '${value.toStringAsFixed(digits)} ${units[unit]}';
}

/// "1 h 05 min", "42 min", "Not played yet".
String formatPlaytime(int? minutes) {
  if (minutes == null) return 'Unknown';
  if (minutes <= 0) return 'Not played yet';
  final h = minutes ~/ 60;
  final m = minutes % 60;
  if (h == 0) return '$m min';
  return m == 0 ? '$h h' : '$h h ${m.toString().padLeft(2, '0')} min';
}

const _months = [
  'Jan',
  'Feb',
  'Mar',
  'Apr',
  'May',
  'Jun',
  'Jul',
  'Aug',
  'Sep',
  'Oct',
  'Nov',
  'Dec',
];

/// "29 Nov 2026, 22:45" in local time, from an ISO-8601 string.
String formatDateTime(String? iso) {
  if (iso == null) return 'Unknown';
  final t = DateTime.tryParse(iso)?.toLocal();
  if (t == null) return iso;
  return '${t.day} ${_months[t.month - 1]} ${t.year}, ${_two(t.hour)}:${_two(t.minute)}';
}

/// "Today", "Yesterday", "3 days ago", or a date.
String formatRelative(String? iso, {DateTime? now}) {
  if (iso == null) return 'Never';
  final t = DateTime.tryParse(iso)?.toLocal();
  if (t == null) return iso;
  final today = (now ?? DateTime.now());
  final d0 = DateTime(today.year, today.month, today.day);
  final d1 = DateTime(t.year, t.month, t.day);
  final days = d0.difference(d1).inDays;
  if (days <= 0) return 'Today';
  if (days == 1) return 'Yesterday';
  if (days < 7) return '$days days ago';
  return '${t.day} ${_months[t.month - 1]} ${t.year}';
}

String formatClock(DateTime t) => '${_two(t.hour)}:${_two(t.minute)}';

String _two(int v) => v.toString().padLeft(2, '0');

/// A short platform tag for tiles, from the RomM slug.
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

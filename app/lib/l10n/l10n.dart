/// Strings (design 05 §5.10). Every user-visible string is a message in
/// `app_en.arb`; gen-l10n turns the ARB files into [AppLocalizations]
/// (`l10n.yaml`). English ships first; a translation is one more
/// `app_<locale>.arb`.
///
/// Widgets read messages with `context.l10n`. Code without a context (the
/// event router, notifiers) hands the toast layer a [LocalizedText], which
/// is worded when it is drawn, in the language shown then.
library;

import 'package:material_ui/material_ui.dart';

import 'app_localizations.dart';

export 'app_localizations.dart';

/// A message worded when it is drawn.
typedef LocalizedText = String Function(AppLocalizations l);

extension L10nContext on BuildContext {
  AppLocalizations get l10n => AppLocalizations.of(this);
}

/// The delegates RommDeck's app widgets take: its own messages and
/// material_ui's (gen-l10n's list names the deprecated
/// `flutter_localizations` Material delegate).
const List<LocalizationsDelegate<Object?>> kLocalizationsDelegates = [
  AppLocalizations.delegate,
  ...GlobalMaterialLocalizations.delegates,
];

/// A stored language preference ("en", "pt-BR") as a [Locale]; null for
/// none (follow the OS) or an unreadable tag.
Locale? localeFromTag(String? tag) {
  if (tag == null || tag.trim().isEmpty) return null;
  final parts = tag.trim().replaceAll('_', '-').split('-');
  String? script;
  String? country;
  for (final p in parts.skip(1)) {
    if (p.length == 4) {
      script = p;
    } else if (p.length == 2 || p.length == 3) {
      country = p.toUpperCase();
    }
  }
  return Locale.fromSubtags(
    languageCode: parts.first.toLowerCase(),
    scriptCode: script,
    countryCode: country,
  );
}

/// The tag stored for a [Locale]: "en", "pt-BR".
String localeTag(Locale locale) => locale.toLanguageTag();

/// The language a chosen tag shows: the translation that matches it best
/// (same language and country, then the same language), else null (the OS
/// list decides, through [MaterialApp]'s resolution).
Locale? supportedLocaleFor(String? tag) {
  final wanted = localeFromTag(tag);
  if (wanted == null) return null;
  const supported = AppLocalizations.supportedLocales;
  for (final l in supported) {
    if (l.languageCode == wanted.languageCode &&
        l.countryCode == wanted.countryCode &&
        l.scriptCode == wanted.scriptCode) {
      return l;
    }
  }
  for (final l in supported) {
    if (l.languageCode == wanted.languageCode) return l;
  }
  return null;
}

/// A language's own name for itself, from its translation ("English").
String languageName(Locale locale) =>
    lookupAppLocalizations(locale).languageName;

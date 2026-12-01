import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';

/// The wizard's state (design 05 §5.5). The core decides the steps and
/// where a run resumes (`rd_core::onboarding`); this keeps the step on
/// screen and what earlier steps found.
@immutable
class OnboardingState {
  const OnboardingState({
    required this.active,
    required this.step,
    this.serverUrl = '',
    this.check,
    this.useToken = false,
  });

  /// The wizard is on screen (Home waits until it finishes).
  final bool active;
  final OnboardingStep step;

  /// The server address the Server step checked.
  final String serverUrl;
  final ServerCheck? check;

  /// The Pair step shows the token fallback instead of the QR code.
  final bool useToken;

  OnboardingState copyWith({
    bool? active,
    OnboardingStep? step,
    String? serverUrl,
    ServerCheck? check,
    bool? useToken,
  }) => OnboardingState(
    active: active ?? this.active,
    step: step ?? this.step,
    serverUrl: serverUrl ?? this.serverUrl,
    check: check ?? this.check,
    useToken: useToken ?? this.useToken,
  );
}

class OnboardingNotifier extends Notifier<OnboardingState> {
  @override
  OnboardingState build() {
    final paired = ref.read(statusProvider).paired;
    // Signing out (paired → not) starts the wizard again.
    ref.listen(statusProvider.select((s) => s.paired), (was, now) {
      if (was == true && !now) {
        state = const OnboardingState(
          active: true,
          step: OnboardingStep.welcome,
        );
      }
    });
    if (paired) unawaited(_resume());
    return OnboardingState(active: !paired, step: OnboardingStep.welcome);
  }

  /// A paired install whose wizard never finished (closed mid-way) opens
  /// where it left off.
  Future<void> _resume() async {
    try {
      final status = await ref.read(bridgeProvider).onboardingStatus();
      final step = status.resume;
      if (!ref.mounted || step == null) return;
      state = OnboardingState(active: true, step: step);
    } catch (_) {
      // Home, as before.
    }
  }

  List<OnboardingStep> get steps => ref.read(bridgeProvider).onboardingSteps();

  void go(OnboardingStep step, {bool useToken = false}) {
    state = state.copyWith(step: step, useToken: useToken);
  }

  /// The next step in the core's order, or Home after the last.
  Future<void> next() async {
    final all = steps;
    final i = all.indexOf(state.step);
    if (i < 0 || i + 1 >= all.length) {
      await finish();
    } else {
      go(all[i + 1]);
    }
  }

  void serverChecked(String url, ServerCheck check) {
    state = state.copyWith(serverUrl: url, check: check);
    go(OnboardingStep.pair);
  }

  /// Paired. A wizard that finished once before (signed out and paired
  /// again) goes straight to Home; a first run goes on to the library.
  Future<void> paired() async {
    var completed = false;
    try {
      completed = (await ref.read(bridgeProvider).onboardingStatus()).completed;
    } catch (_) {
      // Carry on with the steps.
    }
    if (!ref.mounted) return;
    if (completed) {
      await finish();
    } else {
      go(OnboardingStep.libraryFolder);
    }
  }

  /// Where B goes from the current step; null when it goes nowhere (the
  /// first step, and the library step: pairing is done by then).
  OnboardingStep? get backStep => switch (state.step) {
    OnboardingStep.welcome => null,
    OnboardingStep.server => OnboardingStep.welcome,
    OnboardingStep.pair => OnboardingStep.server,
    OnboardingStep.libraryFolder => null,
    OnboardingStep.emulators => OnboardingStep.libraryFolder,
    OnboardingStep.firstSync => OnboardingStep.emulators,
  };

  /// Home: the wizard is done.
  Future<void> finish() async {
    try {
      await ref.read(bridgeProvider).onboardingFinish();
    } catch (_) {
      // It shows again next time the app starts unpaired.
    }
    if (ref.mounted) state = state.copyWith(active: false);
  }
}

final onboardingProvider =
    NotifierProvider<OnboardingNotifier, OnboardingState>(
      OnboardingNotifier.new,
    );

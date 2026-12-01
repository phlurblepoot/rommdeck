import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../onboarding/emulators_step.dart';
import '../onboarding/first_sync_step.dart';
import '../onboarding/library_step.dart';
import '../onboarding/onboarding_controller.dart';
import '../onboarding/pair_step.dart';
import '../onboarding/server_step.dart';
import '../onboarding/welcome_step.dart';
import '../shell/background.dart';
import '../shell/bottom_bar.dart';
import '../shell/toasts.dart';
import '../theme/frame_times.dart';
import '../theme/tokens.dart';
import '../widgets/glass.dart';

/// First run (design 05 §5.5 Onboarding): 1 Welcome, 2 Server address,
/// 3 Pair, 4 Library folder, 5 Emulators, 7 First sync, then Home. Step 6,
/// Displays, arrives with multi-display support (Milestone 3). The core
/// decides the steps and where a run resumes (`api::setup`); each step is
/// a widget in `onboarding/`, and Settings reopens the server, library
/// and emulator steps on their own.
///
/// Back (B) goes to the previous step, except from the library step:
/// pairing is done by then. Back on the pairing step cancels the pairing.
class OnboardingPage extends ConsumerWidget {
  const OnboardingPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(onboardingProvider);
    final flow = ref.read(onboardingProvider.notifier);
    final step = state.step;
    final content = switch (step) {
      OnboardingStep.welcome => WelcomeStep(
        onNext: () => flow.go(OnboardingStep.server),
      ),
      OnboardingStep.server => ServerStep(
        initialUrl: state.serverUrl.isEmpty ? null : state.serverUrl,
        onChecked: flow.serverChecked,
      ),
      OnboardingStep.pair => PairStep(
        serverUrl: state.serverUrl,
        check: state.check,
        useToken: state.useToken,
        onUseToken: (token) => flow.go(OnboardingStep.pair, useToken: token),
        onPaired: flow.paired,
        onCancel: () => flow.go(OnboardingStep.server),
      ),
      OnboardingStep.libraryFolder => LibraryStep(onDone: flow.next),
      OnboardingStep.emulators => EmulatorsStep(onDone: flow.next),
      OnboardingStep.firstSync => FirstSyncStep(onDone: flow.finish),
    };
    final back = state.step == OnboardingStep.pair && state.useToken
        ? OnboardingStep.pair
        : flow.backStep;
    return NavCommandListener(
      onCommand: (command) {
        if (command != NavCommand.back || back == null) return false;
        flow.go(back);
        return true;
      },
      child: Material(
        type: MaterialType.transparency,
        child: Stack(
          fit: StackFit.expand,
          children: [
            FramePageLabel(
              label: 'onboarding/${step.name}',
              child: const SizedBox.shrink(),
            ),
            const ShellBackground(),
            SafeArea(
              child: Column(
                children: [
                  Expanded(
                    child: Center(
                      child: SingleChildScrollView(
                        padding: const EdgeInsets.all(RdSpace.xl),
                        // A step that grows (the RetroArch card arriving)
                        // must not push the focused action off screen.
                        child: NavKeepFocusVisible(
                          child: ConstrainedBox(
                            constraints: const BoxConstraints(maxWidth: 860),
                            child: GlassPanel(
                              padding: const EdgeInsets.all(RdSpace.xxl),
                              child: AnimatedSwitcher(
                                duration: context.motion.medium,
                                layoutBuilder: (current, previous) => Stack(
                                  alignment: Alignment.topCenter,
                                  children: [...previous, ?current],
                                ),
                                child: NavScope(
                                  key: ValueKey(
                                    '${step.name}/${state.useToken}',
                                  ),
                                  scopeId: 'onboarding/${step.name}',
                                  child: content,
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                  Padding(
                    padding: const EdgeInsets.fromLTRB(
                      RdSpace.xl,
                      0,
                      RdSpace.xl,
                      RdSpace.lg,
                    ),
                    child: ValueListenableBuilder<NavFocusInfo>(
                      valueListenable: NavRoot.of(context).focusInfo,
                      builder: (context, info, _) => Row(
                        children: [
                          ButtonHints(
                            hints: [
                              if (back != null)
                                ButtonHint(
                                  NavCommand.back,
                                  step == OnboardingStep.pair && !state.useToken
                                      ? context.l10n.hintCancel
                                      : context.l10n.hintBack,
                                ),
                            ],
                          ),
                          const Spacer(),
                          _StepDots(
                            steps: ref.read(bridgeProvider).onboardingSteps(),
                            step: step,
                          ),
                          const Spacer(),
                          ButtonHints(
                            hints: [
                              if (info.canConfirm)
                                ButtonHint(
                                  NavCommand.confirm,
                                  info.confirmLabel ?? context.l10n.hintSelect,
                                ),
                            ],
                          ),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            ),
            // Pairing's "Connected" and setup problems show as toasts.
            const ToastHost(),
          ],
        ),
      ),
    );
  }
}

class _StepDots extends StatelessWidget {
  const _StepDots({required this.steps, required this.step});

  final List<OnboardingStep> steps;
  final OnboardingStep step;

  @override
  Widget build(BuildContext context) {
    final index = steps.indexOf(step);
    return Semantics(
      container: true,
      label: context.l10n.onboardingStepOf(index + 1, steps.length),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (var i = 0; i < steps.length; i++)
            AnimatedContainer(
              duration: context.motion.medium,
              curve: Curves.easeOutBack,
              margin: const EdgeInsets.symmetric(horizontal: 3),
              width: i == index ? 24 : 8,
              height: 8,
              decoration: BoxDecoration(
                gradient: i == index ? context.rd.accent : null,
                color: i == index
                    ? null
                    : context.rd.textFaint.withValues(
                        alpha: i < index ? 0.9 : 0.4,
                      ),
                borderRadius: BorderRadius.circular(4),
              ),
            ),
        ],
      ),
    );
  }
}

import 'package:material_ui/material_ui.dart';

import '../../core/design/quira_tokens.dart';
import '../../shared/widgets/exam_card.dart';
import '../../shared/widgets/quira_badge.dart';
import '../../shared/widgets/quira_brand.dart';
import '../../shared/widgets/quira_button.dart';
import '../../shared/widgets/quira_layout.dart';
import '../../shared/widgets/quira_progress.dart';
import '../../shared/widgets/quira_text_field.dart';
import '../../shared/widgets/subject_tile.dart';
import 'data/onboarding_repository.dart';
import 'domain/onboarding_profile.dart';
import 'domain/onboarding_rules.dart';
import 'domain/subject_catalogue.dart';
import 'onboarding_controller.dart';

enum OnboardingMode { firstRun, edit }

class OnboardingScreen extends StatefulWidget {
  const OnboardingScreen({
    required this.repository,
    required this.initialProfile,
    super.key,
    this.mode = OnboardingMode.firstRun,
    this.onCompleted,
  });

  final OnboardingRepository repository;
  final OnboardingProfile initialProfile;
  final OnboardingMode mode;
  final ValueChanged<OnboardingProfile>? onCompleted;

  @override
  State<OnboardingScreen> createState() => _OnboardingScreenState();
}

class _OnboardingScreenState extends State<OnboardingScreen> {
  late final OnboardingController _controller;
  late final TextEditingController _nameController;

  @override
  void initState() {
    super.initState();
    _controller = OnboardingController(
      repository: widget.repository,
      initialProfile: widget.initialProfile,
      autosaveDraft: widget.mode == OnboardingMode.firstRun,
    );
    _nameController = TextEditingController(text: widget.initialProfile.name);
  }

  @override
  void dispose() {
    _controller.dispose();
    _nameController.dispose();
    super.dispose();
  }

  bool get _editing => widget.mode == OnboardingMode.edit;

  void _toggleSubject(String code) {
    final result = _controller.toggleSubject(code);
    if (result.changed) return;

    final message = _controller.refusalMessage(result.reason, code);
    if (message.isEmpty) return;

    final messenger = ScaffoldMessenger.of(context);
    messenger
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(message),
          duration: const Duration(milliseconds: 2600),
        ),
      );
  }

  Future<void> _continue() async {
    _controller.updateName(_nameController.text);
    FocusScope.of(context).unfocus();

    final profile = await _controller.complete();
    if (!mounted || profile == null) return;

    if (_editing) {
      Navigator.of(context).pop(profile);
    } else {
      widget.onCompleted?.call(profile);
    }
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: _editing,
      child: Scaffold(
        backgroundColor: QuiraColors.transparent,
        body: Stack(
          children: [
            Positioned.fill(
              child: AnimatedBuilder(
                animation: _controller,
                builder: (context, _) {
                  final selection = _controller.selection;

                  return SafeArea(
                    bottom: false,
                    child: LayoutBuilder(
                      builder: (context, constraints) {
                        final horizontal = constraints.maxWidth >= 720
                            ? QuiraSpacing.xxxl
                            : QuiraSpacing.lg;

                        return SingleChildScrollView(
                          keyboardDismissBehavior:
                              ScrollViewKeyboardDismissBehavior.onDrag,
                          padding: EdgeInsets.fromLTRB(
                            horizontal,
                            QuiraSpacing.sm,
                            horizontal,
                            QuiraSpacing.xxl,
                          ),
                          child: Center(
                            child: ConstrainedBox(
                              constraints: const BoxConstraints(maxWidth: 760),
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  _buildTopBar(),
                                  const SizedBox(height: QuiraSpacing.xl),
                                  Text(
                                    _editing
                                        ? 'Edit your setup'
                                        : "Let's get started",
                                    style: QuiraType.displayLarge,
                                  ),
                                  const SizedBox(height: QuiraSpacing.xs),
                                  Text(
                                    _editing
                                        ? 'Change your examination or subjects.'
                                        : 'Choose your examination and the subjects '
                                              'you are preparing for.',
                                    style: QuiraType.bodyLarge,
                                  ),
                                  const SizedBox(height: QuiraSpacing.xxl),
                                  QuiraTextField(
                                    key: const ValueKey('onboarding-name'),
                                    controller: _nameController,
                                    label: 'Your name',
                                    hintText: 'How should Quira address you?',
                                    optional: true,
                                    maxLength: 80,
                                    textInputAction: TextInputAction.done,
                                    textCapitalization:
                                        TextCapitalization.words,
                                    autofillHints: const [AutofillHints.name],
                                    onChanged: _controller.updateName,
                                  ),
                                  const SizedBox(height: QuiraSpacing.xxl),
                                  const QuiraSectionHeader(
                                    title: 'Examination',
                                    subtitle: 'Subjects depend on the exam',
                                  ),
                                  const SizedBox(height: QuiraSpacing.md),
                                  _buildExamChoices(),
                                  const SizedBox(height: QuiraSpacing.xxl),
                                  _buildSubjectHeader(selection),
                                  const SizedBox(height: QuiraSpacing.md),
                                  _buildSubjects(selection),
                                  const SizedBox(height: QuiraSpacing.xl),
                                ],
                              ),
                            ),
                          ),
                        );
                      },
                    ),
                  );
                },
              ),
            ),
          ],
        ),
        bottomNavigationBar: AnimatedBuilder(
          animation: _controller,
          builder: (context, _) => _buildActionBar(),
        ),
      ),
    );
  }

  Widget _buildTopBar() {
    return Row(
      children: [
        const QuiraWordmark(size: 22),
        const Spacer(),
        if (_editing)
          IconButton(
            onPressed: () => Navigator.of(context).maybePop(),
            tooltip: 'Cancel editing',
            icon: const Icon(Icons.close_rounded),
          )
        else
          const QuiraBadge(
            label: 'Setup',
            tone: QuiraBadgeTone.brand,
            icon: Icons.tune_rounded,
          ),
      ],
    );
  }

  Widget _buildExamChoices() {
    return LayoutBuilder(
      builder: (context, constraints) {
        final children = [
          for (final exam in Exam.values)
            ExamCard(
              key: ValueKey('exam-${exam.id}'),
              exam: exam,
              selected: _controller.exam == exam,
              onTap: () => _controller.selectExam(exam),
            ),
        ];

        if (constraints.maxWidth < 340) {
          return Column(
            children: [
              children[0],
              const SizedBox(height: QuiraSpacing.sm),
              children[1],
            ],
          );
        }

        return IntrinsicHeight(
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Expanded(child: children[0]),
              const SizedBox(width: QuiraSpacing.sm),
              Expanded(child: children[1]),
            ],
          ),
        );
      },
    );
  }

  Widget _buildSubjectHeader(OnboardingSelection selection) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Expanded(child: Text('Subjects', style: QuiraType.headlineMedium)),
            const SizedBox(width: QuiraSpacing.sm),
            AnimatedSwitcher(
              duration: QuiraMotion.scaled(context, QuiraMotion.fast),
              transitionBuilder: (child, animation) {
                return ScaleTransition(
                  scale: Tween<double>(begin: 0.92, end: 1).animate(
                    CurvedAnimation(
                      parent: animation,
                      curve: QuiraMotion.enter,
                    ),
                  ),
                  child: FadeTransition(opacity: animation, child: child),
                );
              },
              child: QuiraBadge(
                key: ValueKey(selection.countLabel),
                label: selection.countLabel,
                tone: QuiraBadgeTone.accent,
              ),
            ),
          ],
        ),
      ],
    );
  }

  Widget _buildSubjects(OnboardingSelection selection) {
    final subjects = OnboardingRules.visibleSubjects(_controller.exam);

    return LayoutBuilder(
      builder: (context, constraints) {
        final twoColumns = constraints.maxWidth >= 560;
        final width = twoColumns
            ? (constraints.maxWidth - QuiraSpacing.sm) / 2
            : constraints.maxWidth;

        return Wrap(
          spacing: QuiraSpacing.sm,
          runSpacing: QuiraSpacing.xs,
          children: [
            for (final subject in subjects)
              SizedBox(
                width: width,
                child: SubjectTile(
                  key: ValueKey('subject-${subject.code}'),
                  subject: subject,
                  selected: selection.isSelected(subject.code),
                  required: selection.isRequired(subject.code),
                  onTap: () => _toggleSubject(subject.code),
                ),
              ),
          ],
        );
      },
    );
  }

  Widget _buildActionBar() {
    final selection = _controller.selection;
    final canContinue = selection.complete && !_controller.saving;
    final error = _controller.error;

    return DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            QuiraColors.canvas.withValues(alpha: 0),
            QuiraColors.canvas.withValues(alpha: 0.90),
            QuiraColors.canvas,
          ],
          stops: const [0, 0.42, 1],
        ),
      ),
      child: SafeArea(
        top: false,
        minimum: const EdgeInsets.fromLTRB(
          QuiraSpacing.lg,
          QuiraSpacing.sm,
          QuiraSpacing.lg,
          QuiraSpacing.sm,
        ),
        child: Center(
          heightFactor: 1,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 760),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                QuiraProgressBar(
                  value: selection.total == 0
                      ? 0
                      : selection.count / selection.total,
                  height: 5,
                ),
                const SizedBox(height: QuiraSpacing.sm),
                if (error != null) ...[
                  QuiraNotice(
                    message: error,
                    tone: QuiraNoticeTone.error,
                    icon: Icons.error_outline_rounded,
                  ),
                  const SizedBox(height: QuiraSpacing.xs),
                ],
                LayoutBuilder(
                  builder: (context, constraints) {
                    final selectionSummary = Text(
                      selection.complete
                          ? 'All selected'
                          : selection.remainingLabel,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: QuiraType.labelLarge,
                    );

                    final button = QuiraButton(
                      label: _editing ? 'Save changes' : 'Continue',
                      onPressed: canContinue ? _continue : null,
                      loading: _controller.saving,
                      expand: true,
                      icon: _editing
                          ? Icons.check_rounded
                          : Icons.arrow_forward_rounded,
                    );

                    if (constraints.maxWidth < 340) {
                      return Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          selectionSummary,
                          const SizedBox(height: QuiraSpacing.xs),
                          button,
                        ],
                      );
                    }

                    return Row(
                      children: [
                        Expanded(child: selectionSummary),
                        const SizedBox(width: QuiraSpacing.md),
                        SizedBox(width: 172, child: button),
                      ],
                    );
                  },
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

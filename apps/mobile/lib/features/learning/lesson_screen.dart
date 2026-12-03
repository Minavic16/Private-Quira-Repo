import 'package:material_ui/material_ui.dart' hide Feedback;

import '../../core/design/quira_tokens.dart';
import '../../core/network/api_client.dart';
import '../../shared/widgets/quira_badge.dart';
import '../../shared/widgets/quira_button.dart';
import '../../shared/widgets/quira_glass.dart';
import '../../shared/widgets/quira_layout.dart';
import '../../shared/widgets/quira_text_field.dart';
import 'data/learning_repository.dart';
import 'domain/learning_models.dart';
import 'learning_controller.dart';

/// A single lesson session.
///
/// The screen renders only server-returned steps. It never reveals an answer
/// key, invents feedback, or turns one response into a mastery claim.
class LessonScreen extends StatefulWidget {
  const LessonScreen({
    required this.controller,
    required this.launch,
    required this.title,
    super.key,
  });

  final LearningController controller;
  final LessonLaunch launch;
  final String title;

  @override
  State<LessonScreen> createState() => _LessonScreenState();
}

class _LessonScreenState extends State<LessonScreen> {
  final TextEditingController _answer = TextEditingController();
  late NextStep _next = widget.launch.next;
  Feedback? _feedback;
  String? _message;
  String? _queuedMessage;
  bool _busy = false;
  bool _canContinue = false;
  bool _completed = false;

  @override
  void dispose() {
    _answer.dispose();
    super.dispose();
  }

  StepView? get _step => _next.step;

  Future<void> _submit() async {
    final step = _step;
    if (step == null || _busy) return;
    final value = _answer.text.trim();
    if (value.isEmpty) {
      setState(() => _message = 'Write an answer before submitting.');
      return;
    }
    setState(() {
      _busy = true;
      _message = null;
      _queuedMessage = null;
    });
    try {
      final result = await widget.controller.submitResponse(
        sessionId: _next.session.sessionId,
        step: step,
        responseText: value,
      );
      if (!mounted) return;
      setState(() {
        _feedback = result.feedback;
        _canContinue = result.step.status == 'completed';
        if (result.sessionStatus == 'completed') {
          _completed = true;
        }
      });
    } on ResponseQueuedOffline {
      if (!mounted) return;
      setState(() {
        _queuedMessage =
            'Your answer is saved on this device. It will be sent when the '
            'server is reachable. No feedback is invented offline.';
      });
    } on ApiException catch (error) {
      if (!mounted) return;
      setState(() => _message = LearningController.friendlyError(error));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _continue() async {
    if (_busy) return;
    setState(() {
      _busy = true;
      _message = null;
    });
    try {
      final next = await widget.controller.nextStep(_next.session.sessionId);
      if (!mounted) return;
      setState(() {
        _next = next;
        _feedback = null;
        _canContinue = false;
        _answer.clear();
      });
    } on ApiException catch (error) {
      if (!mounted) return;
      setState(() => _message = LearningController.friendlyError(error));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _completeStep() async {
    final step = _step;
    if (step == null || _busy) return;
    setState(() {
      _busy = true;
      _message = null;
    });
    try {
      final next = await widget.controller.completeStep(
        sessionId: _next.session.sessionId,
        stepId: step.stepId,
      );
      if (!mounted) return;
      setState(() {
        _next = next;
        _feedback = null;
        _canContinue = false;
      });
    } on ApiException catch (error) {
      if (!mounted) return;
      setState(() => _message = LearningController.friendlyError(error));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _finish() async {
    if (_busy) return;
    setState(() {
      _busy = true;
      _message = null;
    });
    try {
      await widget.controller.complete(_next.session.sessionId);
      if (!mounted) return;
      setState(() => _completed = true);
    } on ApiException catch (error) {
      if (!mounted) return;
      setState(() => _message = LearningController.friendlyError(error));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _resume() async {
    if (_busy) return;
    setState(() => _busy = true);
    try {
      final session = await widget.controller.resume(_next.session.sessionId);
      final next = await widget.controller.nextStep(session.sessionId);
      if (!mounted) return;
      setState(() => _next = next);
    } on ApiException catch (error) {
      if (!mounted) return;
      setState(() => _message = LearningController.friendlyError(error));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final step = _step;
    return Scaffold(
      backgroundColor: QuiraColors.transparent,
      body: QuiraPage(
        children: [
          Row(
            children: [
              IconButton(
                tooltip: 'Back to lessons',
                onPressed: () => Navigator.of(context).pop(),
                icon: const Icon(Icons.arrow_back_rounded),
              ),
              const SizedBox(width: QuiraSpacing.xs),
              Expanded(
                child: Text(
                  widget.title,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: QuiraType.titleMedium,
                ),
              ),
              QuiraBadge(
                label: _completed ? 'Completed' : 'In progress',
                tone: _completed
                    ? QuiraBadgeTone.success
                    : QuiraBadgeTone.neutral,
              ),
            ],
          ),
          const SizedBox(height: QuiraSpacing.lg),
          if (_completed)
            _completedView()
          else if (step == null)
            _sessionActionView()
          else
            _stepView(step),
        ],
      ),
    );
  }

  Widget _stepView(StepView step) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text('Step ${step.stepIndex + 1}', style: QuiraType.eyebrow),
        const SizedBox(height: QuiraSpacing.xs),
        Text(step.purpose, style: QuiraType.headlineMedium),
        const SizedBox(height: QuiraSpacing.md),
        if (step.transcript != null && step.transcript!.trim().isNotEmpty)
          QuiraGlass(
            tone: QuiraGlassTone.light,
            radius: QuiraRadius.lg,
            padding: const EdgeInsets.all(QuiraSpacing.md),
            child: Text(step.transcript!, style: QuiraType.bodyMedium),
          ),
        if (step.isQuestion) ...[
          const SizedBox(height: QuiraSpacing.md),
          QuiraSurface(
            padding: const EdgeInsets.all(QuiraSpacing.lg),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(step.question!.stem, style: QuiraType.titleLarge),
                const SizedBox(height: QuiraSpacing.lg),
                QuiraTextField(
                  key: const ValueKey('lesson-answer'),
                  controller: _answer,
                  label: 'Your answer',
                  hintText: 'Type your answer',
                  enabled: !_busy && _queuedMessage == null,
                  textInputAction: TextInputAction.done,
                ),
                const SizedBox(height: QuiraSpacing.md),
                QuiraButton(
                  label: _feedback?.isCorrect == true ? 'Answered' : 'Submit',
                  expand: true,
                  loading: _busy,
                  onPressed: _busy || _queuedMessage != null ? null : _submit,
                ),
              ],
            ),
          ),
        ] else ...[
          const SizedBox(height: QuiraSpacing.lg),
          QuiraButton(
            label: 'Mark step done',
            expand: true,
            loading: _busy,
            onPressed: _busy ? null : _completeStep,
          ),
        ],
        if (_feedback != null) ...[
          const SizedBox(height: QuiraSpacing.md),
          _feedbackView(_feedback!),
        ],
        if (_canContinue) ...[
          const SizedBox(height: QuiraSpacing.md),
          QuiraButton(
            label: 'Continue',
            icon: Icons.arrow_forward_rounded,
            expand: true,
            onPressed: _busy ? null : _continue,
          ),
        ],
        if (_queuedMessage != null) ...[
          const SizedBox(height: QuiraSpacing.md),
          QuiraNotice(message: _queuedMessage!, icon: Icons.cloud_off_rounded),
        ],
        if (_message != null) ...[
          const SizedBox(height: QuiraSpacing.md),
          QuiraNotice(message: _message!, tone: QuiraNoticeTone.error),
        ],
        const SizedBox(height: QuiraSpacing.lg),
        Text(
          'A single answer is evidence, not mastery. Quira waits for enough '
          'independent work before it says what you know.',
          style: QuiraType.bodySmall.copyWith(color: QuiraColors.inkMuted),
        ),
      ],
    );
  }

  Widget _feedbackView(Feedback feedback) {
    return QuiraGlass(
      tone: QuiraGlassTone.light,
      radius: QuiraRadius.lg,
      padding: const EdgeInsets.all(QuiraSpacing.md),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Icon(
            feedback.isCorrect
                ? Icons.check_circle_outline_rounded
                : Icons.lightbulb_outline_rounded,
            color: feedback.isCorrect ? QuiraColors.success : QuiraColors.brown,
          ),
          const SizedBox(width: QuiraSpacing.sm),
          Expanded(child: Text(feedback.message, style: QuiraType.bodyMedium)),
        ],
      ),
    );
  }

  Widget _sessionActionView() {
    final action = _next.nextAction;
    if (action == 'resume') {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text('This lesson is paused.', style: QuiraType.headlineMedium),
          const SizedBox(height: QuiraSpacing.md),
          QuiraButton(
            label: 'Resume lesson',
            icon: Icons.play_arrow_rounded,
            loading: _busy,
            onPressed: _busy ? null : _resume,
          ),
          if (_message != null) ...[
            const SizedBox(height: QuiraSpacing.md),
            QuiraNotice(message: _message!, tone: QuiraNoticeTone.error),
          ],
        ],
      );
    }
    if (action == 'complete') {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text('You have reached the end.', style: QuiraType.headlineMedium),
          const SizedBox(height: QuiraSpacing.sm),
          Text(
            'Finishing records your progress. It does not claim mastery from '
            'one lesson.',
            style: QuiraType.bodyMedium,
          ),
          const SizedBox(height: QuiraSpacing.lg),
          QuiraButton(
            label: 'Finish lesson',
            icon: Icons.check_rounded,
            loading: _busy,
            onPressed: _busy ? null : _finish,
          ),
          if (_message != null) ...[
            const SizedBox(height: QuiraSpacing.md),
            QuiraNotice(message: _message!, tone: QuiraNoticeTone.error),
          ],
        ],
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text('Lesson complete', style: QuiraType.headlineMedium),
        const SizedBox(height: QuiraSpacing.sm),
        Text(
          'Your evidence is recorded by the server. Continue to your progress '
          'page to see it by direction and objective, not as a score.',
          style: QuiraType.bodyMedium,
        ),
        const SizedBox(height: QuiraSpacing.lg),
        QuiraButton(
          label: 'Back to lessons',
          onPressed: () => Navigator.of(context).pop(),
        ),
      ],
    );
  }

  Widget _completedView() {
    return QuiraGlass(
      tone: QuiraGlassTone.light,
      radius: QuiraRadius.lg,
      padding: const EdgeInsets.all(QuiraSpacing.lg),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const QuiraBadge(
            label: 'Recorded',
            tone: QuiraBadgeTone.success,
            icon: Icons.check_circle_outline_rounded,
          ),
          const SizedBox(height: QuiraSpacing.md),
          Text('Lesson complete', style: QuiraType.headlineMedium),
          const SizedBox(height: QuiraSpacing.sm),
          Text(
            'The server recorded your work. A single lesson is not a mastery '
            'decision; progress remains evidence-based.',
            style: QuiraType.bodyMedium,
          ),
          const SizedBox(height: QuiraSpacing.lg),
          QuiraButton(
            label: 'Back to lessons',
            expand: true,
            onPressed: () => Navigator.of(context).pop(),
          ),
        ],
      ),
    );
  }
}

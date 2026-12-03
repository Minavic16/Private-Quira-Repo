import 'package:material_ui/material_ui.dart';

import '../../core/design/quira_tokens.dart';
import '../../core/design/subject_visuals.dart';
import '../../core/network/api_client.dart';
import '../../features/learning/domain/learning_models.dart';
import '../../features/learning/learning_controller.dart';
import '../../features/learning/lesson_screen.dart';
import '../../features/onboarding/domain/onboarding_profile.dart';
import '../../features/onboarding/domain/subject_catalogue.dart';
import '../../shared/widgets/quira_brand.dart';
import '../../shared/widgets/quira_button.dart';
import '../../shared/widgets/quira_glass.dart';
import '../../shared/widgets/quira_layout.dart';
import '../../shared/widgets/quira_text_field.dart';
import '../../shared/widgets/subject_emblem.dart';

class LearnScreen extends StatefulWidget {
  const LearnScreen({required this.profile, this.controller, super.key});

  final OnboardingProfile profile;
  final LearningController? controller;

  @override
  State<LearnScreen> createState() => _LearnScreenState();
}

class _LearnScreenState extends State<LearnScreen> {
  final TextEditingController _searchController = TextEditingController();
  String _query = '';
  String? _openingPackage;

  @override
  void initState() {
    super.initState();
    final controller = widget.controller;
    controller?.addListener(_onLearningChanged);
    if (controller != null &&
        !controller.loading &&
        controller.packages.isEmpty) {
      // The shell builds all destinations at once; loading here makes the
      // lessons available without requiring a manual refresh.
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) controller.initialize();
      });
    }
  }

  void _onLearningChanged() {
    if (mounted) setState(() {});
  }

  @override
  void dispose() {
    widget.controller?.removeListener(_onLearningChanged);
    _searchController.dispose();
    super.dispose();
  }

  Future<void> _openLesson(DeliveredPackage package) async {
    final controller = widget.controller;
    if (controller == null || _openingPackage != null) return;
    setState(() => _openingPackage = package.packageKey);
    try {
      final launch = await controller.startLesson(package);
      if (!mounted) return;
      await Navigator.of(context).push(
        MaterialPageRoute<void>(
          builder: (context) => LessonScreen(
            controller: controller,
            launch: launch,
            title: package.title,
          ),
        ),
      );
      if (mounted) {
        await controller.syncPendingResponses();
      }
    } on ApiException catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(LearningController.friendlyError(error))),
      );
    } on FormatException {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('This lesson has no playable steps yet.')),
      );
    } finally {
      if (mounted) setState(() => _openingPackage = null);
    }
  }

  List<Subject> get _filtered {
    final query = _query.trim().toLowerCase();
    if (query.isEmpty) return widget.profile.subjects;
    return widget.profile.subjects
        .where((subject) => subject.title.toLowerCase().contains(query))
        .toList(growable: false);
  }

  void _preview(Subject subject) {
    showModalBottomSheet<void>(
      context: context,
      useSafeArea: true,
      builder: (context) {
        return Padding(
          padding: const EdgeInsets.fromLTRB(
            QuiraSpacing.lg,
            QuiraSpacing.xs,
            QuiraSpacing.lg,
            QuiraSpacing.xl,
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              SubjectEmblem(code: subject.code, size: 52),
              const SizedBox(height: QuiraSpacing.md),
              Text(subject.title, style: QuiraType.displaySmall),
              const SizedBox(height: QuiraSpacing.xs),
              Text(
                'No lessons yet. Your subject choice is saved and its lessons '
                'will appear here when they are available.',
                style: QuiraType.bodyMedium,
              ),
              const SizedBox(height: QuiraSpacing.lg),
              QuiraButton(
                label: 'Close',
                expand: true,
                onPressed: () => Navigator.of(context).pop(),
              ),
            ],
          ),
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final subjects = _filtered;
    final searching = _query.trim().isNotEmpty;
    final featured = !searching && subjects.isNotEmpty ? subjects.first : null;
    final gridSubjects = featured == null
        ? subjects
        : subjects.skip(1).toList(growable: false);

    return QuiraPage(
      children: [
        Row(
          children: [
            if (MediaQuery.sizeOf(context).width < 720)
              const QuiraWordmark(size: 22),
          ],
        ),
        const SizedBox(height: QuiraSpacing.xl),
        Text('Learn', style: QuiraType.displayLarge),
        const SizedBox(height: 6),
        Text('Choose a subject to open it.', style: QuiraType.bodyLarge),
        const SizedBox(height: QuiraSpacing.xl),
        QuiraTextField(
          key: const ValueKey('learn-search'),
          controller: _searchController,
          label: 'Search',
          hintText: 'Find one of your subjects',
          prefixIcon: const Icon(Icons.search_rounded),
          textInputAction: TextInputAction.search,
          textCapitalization: TextCapitalization.none,
          onChanged: (value) => setState(() => _query = value),
        ),
        if (widget.controller != null) ...[
          const SizedBox(height: QuiraSpacing.xl),
          QuiraSectionHeader(
            title: 'Lessons',
            subtitle: 'Released content for your saved subjects.',
            trailing: widget.controller!.loading
                ? const SizedBox(
                    width: 18,
                    height: 18,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : null,
          ),
          const SizedBox(height: QuiraSpacing.md),
          if (widget.controller!.error != null)
            QuiraNotice(
              message: widget.controller!.error!,
              icon: widget.controller!.offline
                  ? Icons.cloud_off_rounded
                  : Icons.info_outline_rounded,
            ),
          if (widget.controller!.packages.isEmpty &&
              !widget.controller!.loading)
            const QuiraEmptyState(
              icon: Icons.menu_book_outlined,
              title: 'No lessons available yet',
              message:
                  'Released lessons will appear here. Your subject choices '
                  'are saved; Quira will not invent content.',
            )
          else
            for (final package in widget.controller!.packages)
              Padding(
                padding: const EdgeInsets.only(bottom: QuiraSpacing.sm),
                child: _LessonCard(
                  key: ValueKey('lesson-${package.packageKey}'),
                  package: package,
                  opening: _openingPackage == package.packageKey,
                  onTap: () => _openLesson(package),
                ),
              ),
        ],
        const SizedBox(height: QuiraSpacing.xl),
        QuiraSectionHeader(
          title: 'Your subjects',
          trailing: Text(
            '${widget.profile.subjectCount} for '
            '${widget.profile.exam.shortLabel}',
            style: QuiraType.bodyMedium.copyWith(color: QuiraColors.inkMuted),
          ),
        ),
        const SizedBox(height: QuiraSpacing.md),
        if (widget.profile.subjects.isEmpty)
          const QuiraEmptyState(
            icon: Icons.tune_rounded,
            title: 'No subjects yet',
            message:
                'Return to setup from Profile to choose your examination '
                'subjects.',
          )
        else if (subjects.isEmpty)
          QuiraEmptyState(
            icon: Icons.search_off_rounded,
            title: 'No matching subjects',
            message: 'Nothing in your setup matches “${_query.trim()}”.',
            action: QuiraButton(
              label: 'Clear search',
              variant: QuiraButtonVariant.secondary,
              size: QuiraButtonSize.compact,
              onPressed: () {
                _searchController.clear();
                setState(() => _query = '');
              },
            ),
          )
        else ...[
          if (featured != null) ...[
            _FeaturedSubject(
              key: ValueKey('learn-${featured.code}'),
              subject: featured,
              onTap: () => _preview(featured),
            ),
            if (gridSubjects.isNotEmpty)
              const SizedBox(height: QuiraSpacing.sm),
          ],
          if (gridSubjects.isNotEmpty)
            LayoutBuilder(
              builder: (context, constraints) {
                final columns = constraints.maxWidth >= 620
                    ? 3
                    : constraints.maxWidth >= 330
                    ? 2
                    : 1;
                final width =
                    (constraints.maxWidth - (QuiraSpacing.sm * (columns - 1))) /
                    columns;

                return Wrap(
                  spacing: QuiraSpacing.sm,
                  runSpacing: QuiraSpacing.sm,
                  children: [
                    for (final subject in gridSubjects)
                      SizedBox(
                        width: width,
                        child: _SubjectCard(
                          key: ValueKey('learn-${subject.code}'),
                          subject: subject,
                          onTap: () => _preview(subject),
                        ),
                      ),
                  ],
                );
              },
            ),
          const SizedBox(height: QuiraSpacing.xl),
          const QuiraEmptyState(
            icon: Icons.menu_book_outlined,
            title: 'No lessons yet',
            message:
                'Your subjects are set. Lessons will appear here when '
                'they are available.',
            accent: QuiraColors.brown,
            background: QuiraColors.accentSoft,
          ),
        ],
      ],
    );
  }
}

class _FeaturedSubject extends StatelessWidget {
  const _FeaturedSubject({
    required this.subject,
    required this.onTap,
    super.key,
  });

  final Subject subject;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: true,
      label: '${subject.title}, featured subject',
      onTap: onTap,
      child: ExcludeSemantics(
        child: QuiraFocusRing(
          radius: QuiraRadius.lg,
          child: Material(
            color: QuiraColors.transparent,
            borderRadius: QuiraRadius.cardLarge,
            child: InkWell(
              onTap: onTap,
              borderRadius: QuiraRadius.cardLarge,
              focusColor: QuiraColors.accent.withValues(alpha: 0.16),
              child: QuiraGlass(
                tone: QuiraGlassTone.light,
                blur: 24,
                radius: QuiraRadius.lg,
                padding: const EdgeInsets.all(QuiraSpacing.lg),
                child: Row(
                  children: [
                    SubjectEmblem(code: subject.code, size: 58),
                    const SizedBox(width: QuiraSpacing.md),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            subject.title,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: QuiraType.displaySmall.copyWith(
                              fontSize: 26,
                            ),
                          ),
                          const SizedBox(height: 4),
                          Text(
                            'Open subject',
                            style: QuiraType.bodySmall.copyWith(
                              color: QuiraColors.inkSecondary,
                            ),
                          ),
                        ],
                      ),
                    ),
                    const Icon(
                      Icons.arrow_forward_rounded,
                      size: 20,
                      color: QuiraColors.brown,
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _SubjectCard extends StatelessWidget {
  const _SubjectCard({required this.subject, required this.onTap, super.key});

  final Subject subject;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final visual = subjectVisual(subject.code);

    return Semantics(
      button: true,
      label: '${subject.title}, open subject',
      onTap: onTap,
      child: ExcludeSemantics(
        child: QuiraFocusRing(
          radius: QuiraRadius.lg,
          child: Material(
            color: visual.soft,
            borderRadius: QuiraRadius.hero,
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              onTap: onTap,
              focusColor: visual.deep.withValues(alpha: 0.14),
              child: Container(
                constraints: const BoxConstraints(minHeight: 168),
                padding: const EdgeInsets.all(18),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        SubjectEmblem(code: subject.code, size: 48),
                        const Spacer(),
                        Icon(
                          Icons.north_east_rounded,
                          size: 18,
                          color: visual.deep,
                        ),
                      ],
                    ),
                    const SizedBox(height: QuiraSpacing.md),
                    Text(
                      subject.title,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: QuiraType.titleMedium.copyWith(
                        color: QuiraColors.ink,
                        fontWeight: FontWeight.w700,
                        fontVariations: const [FontVariation('wght', 700)],
                        height: 1.22,
                      ),
                    ),
                    const SizedBox(height: 3),
                    Text(
                      'Open subject',
                      style: QuiraType.bodySmall.copyWith(color: visual.deep),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _LessonCard extends StatelessWidget {
  const _LessonCard({
    required this.package,
    required this.opening,
    required this.onTap,
    super.key,
  });

  final DeliveredPackage package;
  final bool opening;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: QuiraColors.surface,
      borderRadius: QuiraRadius.cardLarge,
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: opening ? null : onTap,
        child: Padding(
          padding: const EdgeInsets.all(QuiraSpacing.md),
          child: Row(
            children: [
              Container(
                width: 46,
                height: 46,
                decoration: BoxDecoration(
                  color: QuiraColors.accentSoft,
                  borderRadius: BorderRadius.circular(QuiraRadius.sm),
                ),
                child: const Icon(
                  Icons.auto_stories_outlined,
                  color: QuiraColors.brown,
                ),
              ),
              const SizedBox(width: QuiraSpacing.md),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      package.title,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: QuiraType.titleMedium,
                    ),
                    const SizedBox(height: 3),
                    Text(
                      'Lesson · version ${package.packageVersion}',
                      style: QuiraType.bodySmall.copyWith(
                        color: QuiraColors.inkMuted,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: QuiraSpacing.sm),
              if (opening)
                const SizedBox(
                  width: 20,
                  height: 20,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              else
                const Icon(
                  Icons.arrow_forward_rounded,
                  size: 20,
                  color: QuiraColors.brown,
                ),
            ],
          ),
        ),
      ),
    );
  }
}

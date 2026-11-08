import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';
import '../../core/design/subject_visuals.dart';
import '../../features/onboarding/domain/onboarding_profile.dart';
import '../../features/onboarding/domain/subject_catalogue.dart';
import '../../shared/widgets/quira_brand.dart';
import '../../shared/widgets/quira_button.dart';
import '../../shared/widgets/quira_glass.dart';
import '../../shared/widgets/quira_layout.dart';
import '../../shared/widgets/subject_emblem.dart';

class HomeScreen extends StatelessWidget {
  const HomeScreen({
    required this.profile,
    required this.onNavigate,
    super.key,
  });

  final OnboardingProfile profile;
  final ValueChanged<int> onNavigate;

  @override
  Widget build(BuildContext context) {
    final hour = DateTime.now().hour;
    final greeting = hour < 12
        ? 'Good morning'
        : hour < 17
            ? 'Good afternoon'
            : 'Good evening';
    final title = profile.hasName ? profile.name : 'Ready to learn';
    final phone = MediaQuery.sizeOf(context).width < 720;
    final subjects = profile.subjects;

    return QuiraPage(
      children: [
        Row(
          children: [
            if (phone) const QuiraWordmark(size: 22),
            const Spacer(),
            if (phone)
              Semantics(
                button: true,
                label: 'Open profile',
                child: ExcludeSemantics(
                  child: QuiraFocusRing(
                    radius: 21,
                    child: Material(
                      color: QuiraColors.transparent,
                      shape: const CircleBorder(),
                      child: InkWell(
                        onTap: () => onNavigate(3),
                        customBorder: const CircleBorder(),
                        child: QuiraAvatar(initial: profile.initial, size: 42),
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ),
        SizedBox(height: phone ? QuiraSpacing.xl : 0),
        Text(
          greeting.toUpperCase(),
          style: QuiraType.eyebrow.copyWith(letterSpacing: 2),
        ),
        const SizedBox(height: 6),
        Text(
          title,
          maxLines: 2,
          overflow: TextOverflow.ellipsis,
          style: QuiraType.displayLarge,
        ),
        const SizedBox(height: QuiraSpacing.lg),
        SizedBox(
          width: double.infinity,
          child: QuiraGlass(
            tone: QuiraGlassTone.dark,
            radius: QuiraRadius.xl,
            padding: const EdgeInsets.all(QuiraSpacing.lg),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  'Start your first lesson',
                  style: QuiraType.displaySmall.copyWith(
                    color: QuiraColors.onNight,
                  ),
                ),
                const SizedBox(height: QuiraSpacing.xs),
                Text(
                  'Choose a subject and your first lesson will begin here.',
                  style: QuiraType.bodyMedium.copyWith(
                    color: QuiraColors.onNight,
                  ),
                ),
                const SizedBox(height: QuiraSpacing.lg),
                QuiraButton(
                  label: 'Browse subjects',
                  icon: Icons.arrow_forward_rounded,
                  onPressed: () => onNavigate(1),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: QuiraSpacing.xxl),
        QuiraSectionHeader(
          title: 'Your subjects',
          trailing: Text(
            '${subjects.length} for ${profile.exam.shortLabel}',
            style: QuiraType.bodyMedium.copyWith(
              color: QuiraColors.inkMuted,
            ),
          ),
        ),
        const SizedBox(height: QuiraSpacing.md),
        _SubjectGrid(
          subjects: subjects,
          onOpen: () => onNavigate(1),
        ),
      ],
    );
  }
}

class _SubjectGrid extends StatelessWidget {
  const _SubjectGrid({required this.subjects, required this.onOpen});

  final List<Subject> subjects;
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final columns = constraints.maxWidth >= 720 ? 3 : 2;
        final spacing = QuiraSpacing.md;
        final width =
            (constraints.maxWidth - spacing * (columns - 1)) / columns;

        return Wrap(
          spacing: spacing,
          runSpacing: spacing,
          children: [
            for (final subject in subjects)
              SizedBox(
                width: width,
                child: _SubjectCard(subject: subject, onTap: onOpen),
              ),
          ],
        );
      },
    );
  }
}

class _SubjectCard extends StatelessWidget {
  const _SubjectCard({required this.subject, required this.onTap});

  final Subject subject;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final visual = subjectVisual(subject.code);

    return Semantics(
      button: true,
      label: '${subject.title}, open subject',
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
              child: Padding(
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
                      style: QuiraType.bodySmall.copyWith(
                        color: visual.deep,
                      ),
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

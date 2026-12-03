import 'package:material_ui/material_ui.dart';

import '../../core/design/quira_tokens.dart';
import '../../features/onboarding/domain/subject_catalogue.dart';
import 'quira_glass.dart';
import 'quira_layout.dart';

class ExamCard extends StatelessWidget {
  const ExamCard({
    required this.exam,
    required this.selected,
    required this.onTap,
    super.key,
  });

  final Exam exam;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      button: true,
      selected: selected,
      label: '${exam.label}, ${exam.subtitle}, ${exam.totalSubjects} subjects',
      onTap: onTap,
      child: ExcludeSemantics(
        child: QuiraFocusRing(
          radius: QuiraRadius.lg,
          child: Material(
            color: QuiraColors.transparent,
            child: InkWell(
              onTap: onTap,
              borderRadius: QuiraRadius.cardLarge,
              focusColor: selected
                  ? Colors.white.withValues(alpha: 0.18)
                  : QuiraColors.accent.withValues(alpha: 0.16),
              child: selected
                  ? QuiraGlass(
                      tone: QuiraGlassTone.dark,
                      padding: EdgeInsets.zero,
                      radius: QuiraRadius.lg,
                      child: _CardBody(exam: exam, selected: true),
                    )
                  : Container(
                      decoration: BoxDecoration(
                        color: QuiraColors.surface,
                        borderRadius: QuiraRadius.cardLarge,
                        border: Border.all(color: QuiraColors.line),
                        boxShadow: QuiraElevation.flat,
                      ),
                      child: _CardBody(exam: exam, selected: false),
                    ),
            ),
          ),
        ),
      ),
    );
  }
}

class _CardBody extends StatelessWidget {
  const _CardBody({required this.exam, required this.selected});

  final Exam exam;
  final bool selected;

  @override
  Widget build(BuildContext context) {
    final foreground = selected ? QuiraColors.onNight : QuiraColors.ink;
    final muted = selected ? QuiraColors.onNight : QuiraColors.inkSecondary;
    final icon = exam == Exam.jamb
        ? Icons.account_balance_outlined
        : Icons.workspace_premium_outlined;

    return Padding(
      padding: const EdgeInsets.all(QuiraSpacing.md),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Container(
                width: 34,
                height: 34,
                decoration: BoxDecoration(
                  color: selected
                      ? Colors.white.withValues(alpha: 0.12)
                      : QuiraColors.brownSoft,
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Icon(
                  icon,
                  size: 18,
                  color: selected ? QuiraColors.onNight : QuiraColors.brown,
                ),
              ),
              const Spacer(),
              AnimatedSwitcher(
                duration: QuiraMotion.scaled(context, QuiraMotion.fast),
                child: selected
                    ? Container(
                        key: const ValueKey('selected'),
                        width: 24,
                        height: 24,
                        decoration: const BoxDecoration(
                          color: QuiraColors.accent,
                          shape: BoxShape.circle,
                        ),
                        child: const Icon(
                          Icons.check_rounded,
                          size: 15,
                          color: QuiraColors.onAccent,
                        ),
                      )
                    : Container(
                        key: const ValueKey('unselected'),
                        width: 24,
                        height: 24,
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          border: Border.all(color: QuiraColors.lineStrong),
                        ),
                      ),
              ),
            ],
          ),
          const SizedBox(height: QuiraSpacing.md),
          Align(
            alignment: Alignment.centerLeft,
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: Text(
                exam.label,
                maxLines: 1,
                style: QuiraType.displaySmall.copyWith(
                  fontSize: 21,
                  color: foreground,
                ),
              ),
            ),
          ),
          const SizedBox(height: 4),
          Text(
            exam.subtitle,
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: QuiraType.bodySmall.copyWith(color: muted),
          ),
          const SizedBox(height: QuiraSpacing.sm),
          Text(
            '${exam.totalSubjects} subjects',
            style: QuiraType.labelSmall.copyWith(
              color: selected ? QuiraColors.accentSoft : QuiraColors.inkMuted,
            ),
          ),
        ],
      ),
    );
  }
}

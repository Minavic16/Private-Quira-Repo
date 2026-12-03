import 'package:material_ui/material_ui.dart';

import '../../core/design/quira_tokens.dart';
import '../../shared/widgets/quira_brand.dart';
import '../../shared/widgets/quira_glass.dart';
import 'quira_destination.dart';

class QuiraBottomNav extends StatelessWidget {
  const QuiraBottomNav({
    required this.currentIndex,
    required this.onSelected,
    super.key,
  });

  final int currentIndex;
  final ValueChanged<int> onSelected;

  @override
  Widget build(BuildContext context) {
    return QuiraGlass(
      tone: QuiraGlassTone.light,
      radius: 28,
      blur: 24,
      specular: false,
      padding: const EdgeInsets.all(6),
      child: SizedBox(
        height: 58,
        child: Row(
          children: [
            for (var index = 0; index < QuiraDestination.values.length; index++)
              Expanded(
                child: _NavItem(
                  key: ValueKey('nav-${QuiraDestination.values[index].name}'),
                  destination: QuiraDestination.values[index],
                  selected: currentIndex == index,
                  onTap: () => onSelected(index),
                  compact: true,
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class QuiraNavRail extends StatelessWidget {
  const QuiraNavRail({
    required this.currentIndex,
    required this.onSelected,
    super.key,
  });

  final int currentIndex;
  final ValueChanged<int> onSelected;

  @override
  Widget build(BuildContext context) {
    return SafeArea(
      right: false,
      child: Container(
        width: 104,
        decoration: BoxDecoration(
          color: QuiraColors.surface.withValues(alpha: 0.58),
          border: Border(
            right: BorderSide(color: QuiraColors.line.withValues(alpha: 0.55)),
          ),
        ),
        child: Column(
          children: [
            const Padding(
              padding: EdgeInsets.fromLTRB(
                0,
                QuiraSpacing.lg,
                0,
                QuiraSpacing.xxl,
              ),
              child: QuiraWordmark(size: 19),
            ),
            for (var index = 0; index < QuiraDestination.values.length; index++)
              Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: QuiraSpacing.xs,
                  vertical: 2,
                ),
                child: _NavItem(
                  key: ValueKey('nav-${QuiraDestination.values[index].name}'),
                  destination: QuiraDestination.values[index],
                  selected: currentIndex == index,
                  onTap: () => onSelected(index),
                  compact: false,
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _NavItem extends StatelessWidget {
  const _NavItem({
    required this.destination,
    required this.selected,
    required this.onTap,
    required this.compact,
    super.key,
  });

  final QuiraDestination destination;
  final bool selected;
  final VoidCallback onTap;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final foreground = selected ? QuiraColors.ink : QuiraColors.inkMuted;

    return Semantics(
      container: true,
      button: true,
      selected: selected,
      label: destination.label,
      onTap: onTap,
      child: ExcludeSemantics(
        child: Material(
          color: QuiraColors.transparent,
          child: InkWell(
            onTap: onTap,
            borderRadius: BorderRadius.circular(QuiraRadius.sm),
            focusColor: QuiraColors.accent.withValues(alpha: 0.16),
            child: AnimatedContainer(
              duration: QuiraMotion.scaled(context, QuiraMotion.standard),
              curve: QuiraMotion.move,
              constraints: const BoxConstraints(minHeight: 52),
              padding: EdgeInsets.symmetric(
                horizontal: 2,
                vertical: compact ? 6 : QuiraSpacing.sm,
              ),
              decoration: const BoxDecoration(color: QuiraColors.transparent),
              child: Stack(
                alignment: Alignment.bottomCenter,
                children: [
                  Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(
                        selected ? destination.selectedIcon : destination.icon,
                        size: compact ? 21 : 23,
                        color: foreground,
                      ),
                      const SizedBox(height: 4),
                      Text(
                        destination.label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: QuiraType.navLabel.copyWith(
                          color: foreground,
                          fontWeight: selected
                              ? FontWeight.w700
                              : FontWeight.w600,
                          fontVariations: [
                            FontVariation('wght', selected ? 700 : 600),
                          ],
                        ),
                      ),
                      const SizedBox(height: 4),
                    ],
                  ),
                  if (selected)
                    Container(
                      width: 16,
                      height: 3,
                      decoration: const BoxDecoration(
                        color: QuiraColors.accent,
                        borderRadius: BorderRadius.all(
                          Radius.circular(QuiraRadius.pill),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

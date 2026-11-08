import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';
import '../home/home_screen.dart';
import '../learn/learn_screen.dart';
import '../onboarding/domain/onboarding_profile.dart';
import '../profile/profile_screen.dart';
import '../progress/progress_screen.dart';
import 'quira_nav.dart';

class QuiraShell extends StatefulWidget {
  const QuiraShell({
    required this.profile,
    required this.onEditSetup,
    super.key,
  });

  final OnboardingProfile profile;
  final Future<void> Function() onEditSetup;

  @override
  State<QuiraShell> createState() => _QuiraShellState();
}

class _QuiraShellState extends State<QuiraShell> {
  int _index = 0;

  void _select(int index) {
    if (index == _index) return;
    setState(() => _index = index);
  }

  @override
  Widget build(BuildContext context) {
    final pages = [
      HomeScreen(profile: widget.profile, onNavigate: _select),
      LearnScreen(profile: widget.profile),
      ProgressScreen(profile: widget.profile),
      ProfileScreen(
        profile: widget.profile,
        onEditSetup: widget.onEditSetup,
      ),
    ];

    final wide = MediaQuery.sizeOf(context).width >= 720;
    final content = IndexedStack(
      index: _index,
      children: [
        for (var index = 0; index < pages.length; index += 1)
          KeyedSubtree(
            key: ValueKey('destination-$index'),
            child: pages[index],
          ),
      ],
    );

    return PopScope(
      canPop: _index == 0,
      onPopInvokedWithResult: (didPop, result) {
        if (didPop) return;
        setState(() => _index = 0);
      },
      child: Scaffold(
        backgroundColor: QuiraColors.transparent,
        body: wide
            ? Row(
                children: [
                  QuiraNavRail(
                    currentIndex: _index,
                    onSelected: _select,
                  ),
                  Expanded(child: content),
                ],
              )
            : Stack(
                children: [
                  Positioned.fill(child: content),
                  Positioned(
                    left: 0,
                    right: 0,
                    bottom: 0,
                    child: SafeArea(
                      top: false,
                      minimum: const EdgeInsets.fromLTRB(
                        12,
                        0,
                        12,
                        12,
                      ),
                      child: Center(
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 520),
                          child: QuiraBottomNav(
                            currentIndex: _index,
                            onSelected: _select,
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
      ),
    );
  }
}

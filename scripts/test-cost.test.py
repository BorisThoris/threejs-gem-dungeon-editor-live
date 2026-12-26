"""Small positive and negative checks of the isolated cost gate."""
import json
from pathlib import Path
import runpy
import sys
import unittest

cost = runpy.run_path('scripts/test-cost.py')
plan = runpy.run_path('scripts/test-ether.py')
graph = json.loads(Path('scripts/test-impact.json').read_text())


class Costs(unittest.TestCase):
    def test_one_process_counts_all_workers(self):
        parse = cost['parse']
        t = ' malloc| 3 0 0\n realloc| 2 0 0\n calloc| 1 0 0\n[ether-cost] 2 3 400\n[ether-cost] 4 5 600'
        self.assertEqual(parse(t), dict(allocations=6, worlds=6, floors=8, steps=1000))
        with self.assertRaises(ValueError):
            parse('no data')

    def test_every_metric_can_fail(self):
        limits = json.loads(Path('scripts/test-cost.json').read_text())
        good = dict.fromkeys(cost['METRICS'], 10)
        for k in good:
            self.assertTrue(cost['regressions']({**good, k: limits['max'][k]+1}, None, limits))
            self.assertTrue(cost['regressions']({**good, k: limits['noise'][k]+100}, good, limits))
        self.assertFalse(cost['regressions'](good, good, limits))

    def test_new_case_scan(self):
        self.assertEqual(cost['tests']('#[test] fn one(){}\n#[test]\n#[ignore = "report"]\nfn two(){}\n#[test]\n#[should_panic]\nfn three(){}'), {'one','three'})

        self.assertEqual(cost['tests']('#[ignore] #[test] fn manual() {}'), set())

    def test_unmeasured_counters_are_absent(self):
        limits = json.loads(Path('scripts/test-cost.json').read_text())
        self.assertFalse(cost['regressions'](dict(cpu_ms=1), None, limits))

    def test_impact_rules_refer_to_real_cases(self):
        for rule in graph.values():
            for case in rule['checks']:
                target, name = case.split('/')
                self.assertIn(name, cost['tests'](Path(f'crates/core/tests/{target}.rs').read_text()))
        names, cases = plan['impacted'](['crates/core/src/ways.rs'], graph)
        self.assertEqual(set(names), {'saves', 'passage', 'waterfall'})
        self.assertIn(('fuzz', 'a_save_makes_nobody_who_could_not_be'), cases)
        self.assertIn(('links', 'the_gate_stair_opens_into_the_same_world_for_players_and_matter'), cases)
        self.assertEqual(plan['impacted'](['docs/README.md'], graph), ([], []))
        self.assertEqual(plan['impacted'](['crates/matter/sheets/wick.txt'], graph)[0], ['creatures'])

    def test_smoke_is_not_a_slow_sweep(self):
        jobs = list(plan['exact'](list(plan['SMOKE'].items())))
        self.assertEqual(len(jobs), 1)
        self.assertNotIn('SLOW', jobs[0][1])
        self.assertEqual(next(plan['exact']([('save','case')], full=True))[1]['SLOW'], '1')

    @unittest.skipUnless(sys.platform == 'linux', 'Linux process counters')
    def test_missing_case_is_not_a_measurement(self):
        with self.assertRaisesRegex(ValueError, 'missing or failed'):
            cost['measured'](dict(file='/usr/bin/true', dir='.'), 'not_a_test', False, 2)


if __name__ == '__main__':
    unittest.main()

"""Release gates reject source/version mismatch and package tampering."""
import json
from pathlib import Path
import tempfile
import unittest
from release import version,verify_package,digest,source_hash,check_evidence,portable_guide

class ReleaseTests(unittest.TestCase):
    def test_version_disagreement_is_rejected(self):
        with tempfile.TemporaryDirectory()as d:
            p=Path(d);(p/'Cargo.toml').write_text('[workspace.package]\nversion="0.3.0-dev.1"\n');(p/'VERSION').write_text('0.2.0-dev.1')
            with self.assertRaisesRegex(ValueError,'mismatch'):version(p)
            (p/'VERSION').write_text('0.3.0-dev.1');self.assertEqual(version(p),'0.3.0-dev.1')
    def test_modified_artifact_is_rejected_before_execution(self):
        with tempfile.TemporaryDirectory()as d:
            p=Path(d);asset=p/'asset.bin';asset.write_bytes(b'original');info={'version':'0.3.0-dev.1','files':{'asset.bin':digest(asset)}};(p/'build-info.json').write_text(json.dumps(info));asset.write_bytes(b'altered')
            with self.assertRaisesRegex(ValueError,'integrity'):verify_package(p)
    def test_outside_package_paths_are_rejected(self):
        with tempfile.TemporaryDirectory()as d:
            p=Path(d);(p/'build-info.json').write_text(json.dumps({'version':'0.3.0-dev.1','files':{'../outside':'x'}}))
            with self.assertRaisesRegex(ValueError,'integrity'):verify_package(p)
    def test_source_fingerprint_covers_validation_and_documentation_inputs(self):
        with tempfile.TemporaryDirectory()as d:
            p=Path(d);(p/'quality').mkdir();(p/'docs').mkdir();(p/'Cargo.toml').write_text('source');(p/'quality/gate.py').write_text('first');(p/'docs/guide.md').write_text('draft');first=source_hash(p);(p/'quality/gate.py').write_text('changed');second=source_hash(p);self.assertNotEqual(first,second);(p/'docs/guide.md').write_text('updated');self.assertNotEqual(second,source_hash(p))
    def test_failed_or_running_gate_cannot_be_packaged(self):
        for status in ['Running','Failed','Not run']:
            with self.assertRaisesRegex(ValueError,'not Passed'):check_evidence({'status':status})
    def test_role_weights_and_ten_separate_minima(self):
        from assess_release import weighted,AREAS
        self.assertEqual(weighted((10,0,0)),2);self.assertEqual(weighted((0,10,0)),2);self.assertEqual(weighted((0,0,10)),6);self.assertEqual(len(AREAS),10);self.assertEqual(len({r[0]for r in AREAS}),10)
    def test_portable_documentation_does_not_link_to_missing_source_tree(self):
        source='[sdk](../engineering/PLAYABLE_SDK.md) [test](../../quality/game.py) [official](https://example.org/page) [section](#part)'
        result=portable_guide(source,{'PLAYABLE_SDK.md'})
        self.assertIn('[sdk](PLAYABLE_SDK.md)',result);self.assertNotIn('](../../quality/',result)
        self.assertIn('source reference: `../../quality/game.py`',result);self.assertIn('[official](https://example.org/page)',result);self.assertIn('[section](#part)',result)

    def test_published_release_evidence_cannot_be_rerun_in_place(self):
        from release import require_unpublished_version
        with tempfile.TemporaryDirectory()as directory:
            base=Path(directory);root=base/'repository';root.mkdir();require_unpublished_version('0.0.1-dev.1',root)
            package=base/'dist/torutgen-0.0.1-dev.1';package.mkdir(parents=True);proof=root/'evidence.json';proof.write_text('preserved')
            with self.assertRaisesRegex(ValueError,'Preserved published'):require_unpublished_version('0.0.1-dev.1',root)
            self.assertEqual(proof.read_text(),'preserved')

if __name__=='__main__':unittest.main()

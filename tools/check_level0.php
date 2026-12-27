<?php
// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
// Offline integration test for a Polar Mapper fixture and an external
// checkout of Zverik/Level0. No web session or OSM API account is used.
if (PHP_SAPI !== 'cli' || $argc !== 3 || ini_get('allow_url_fopen')) {
    fwrite(STDERR, "Run php -d allow_url_fopen=0 tools/check_level0.php LEVEL0_WWW FIXTURE_DIR\n");
    exit(2);
}
function check($ok, $message) {
    if (!$ok) throw new RuntimeException($message);
}
const GENERATOR = 'Level0 v1.3';
const USER_AGENT = 'Polar Mapper offline regression';
const MAX_REQUEST_OBJECTS = 500;
$dir = realpath($argv[2]);
$www = realpath($argv[1]);
check($dir && $www && is_file("$dir/baseline.osm") && is_file("$dir/edited.l0l"), 'Missing input');
$hashes = [
    'core.php' => 'e80522c7b4e30e8593e7aa15414a2c203faf5bdf5a9a9b3850e4f8aadf347228',
    'osmapi.php' => 'a2cefbd905afdaaa4ecacc1e5f37469b22ff0205d5f3ac0bb67d72c87964b9fe',
    'level0l.php' => '3cc4be0da798a00c4d4b5e43eeefcfd48cc939a09a1e86f5da8d662f3da328f8',
];
foreach ($hashes as $file => $digest)
    check(hash_file('sha256', "$www/$file") === $digest, "Unexpected Level0 revision of $file");
chdir($www);
set_include_path($www);
require "$www/osmapi.php";
require "$www/core.php";
define('SQLITE_DB', sys_get_temp_dir().'/polar-level0-'.bin2hex(random_bytes(12)).'.db');
register_shutdown_function(function() {
    foreach (['', '-wal', '-shm'] as $suffix) {
        if (is_file(SQLITE_DB.$suffix)) unlink(SQLITE_DB.$suffix);
    }
});
$l0id = 1;
$messages = $validation = [];
$error = false;
$text = '';
$_REQUEST['replace'] = true;
update_data_array(["$dir/baseline.osm"]);
check(!$error && !$messages && !$validation, 'Failed to import baseline');
$basedata = $userdata = [];
read_base();
check(!$error && count($basedata) === 8, 'Missing stored baseline');
parse_text(file_get_contents("$dir/edited.l0l"));
check(!$validation, 'Level0 rejected the edited text');
$items = prepare_export();
check(is_array($items), 'Failed to prepare osmChange');
$xml = new DOMDocument();
check($xml->loadXML(create_osc($items, 1234), LIBXML_NONET), 'Invalid osmChange');
$xp = new DOMXPath($xml);
foreach (['create'=>4, 'modify'=>3, 'delete'=>3] as $action=>$count)
    check($xp->query("/osmChange/$action/*")->length === $count, "Unexpected $action count");
$created = $xp->query('/osmChange/create/relation');
check($created->length === 2, 'Missing relation creations');
[$child, $parent] = iterator_to_array($created, false);
check($xp->query("member[@type='way' and @ref='-2' and @role='']", $child)->length === 1,
      'Missing child way or illegal forward reference');
$childId = $child->getAttribute('id');
$parentId = $parent->getAttribute('id');
check($xp->query("member[@type='relation' and @ref='$childId' and @role='part']", $parent)->length === 1,
      'Broken child reference');
$members = $xp->query("/osmChange/modify/relation[@id='1' and @version='8']/member");
$actual = [];
foreach ($members as $m)
    $actual[] = [$m->getAttribute('type'), $m->getAttribute('ref'), $m->getAttribute('role')];
check($actual === [['relation',$parentId,'part'],['node','1','label'],['way','1',''],['node','1','second & third']],
      'Changed relation version, member order, repeated reference or role');
check($xp->query("/osmChange/delete/relation[@id='2' and @version='9']")->length === 1,
      'Missing explicit relation deletion');
echo "Passed Level0 1.3 offline import, validation and osmChange checks.\n";

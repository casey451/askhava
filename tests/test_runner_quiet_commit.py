"""T897, rule (b), D-3728: quiet commit evidence; no TD rows, fake data only."""
from datetime import datetime, timedelta, timezone
import json
import os
from pathlib import Path
import subprocess

import pytest
from runner import review_proof as rp
from test_runner_review_proof import approve, check, commit, tx, _merge, BRANCH  # noqa: F401
from test_runner_live import MODELS, git, ident

STAMP = datetime(2026, 11, 30, 18, tzinfo=timezone.utc)
SUBJECT = 'quiet work'


@pytest.fixture()
def work(tmp_path, monkeypatch):
    """Set base commits strictly before the quiet call; no host-clock assumptions."""
    base_time = (STAMP - timedelta(hours=1)).isoformat()
    monkeypatch.setenv('GIT_AUTHOR_DATE', base_time)
    monkeypatch.setenv('GIT_COMMITTER_DATE', base_time)
    root = tmp_path / 'w'
    git(tmp_path, 'init', '-q', '-b', 'main', str(root))
    ident(root)
    main, _ = commit(root, 'README.md', 'fake', 'main')
    git(root, 'checkout', '-q', '-b', BRANCH)
    c1, out1 = commit(root, 'docs/k10/a.md', 'one', 'first work')
    return {'root': root, 'main': main, 'c1': c1, 'out1': out1, 'home': tmp_path / 'home'}


def quiet(w, subject=SUBJECT, seconds=0, amend=False):
    """Create an actual dated quiet commit and return its SHA."""
    root = w['root']
    (root / 'docs/k10/a.md').write_text(str(seconds) + str(amend) + subject)
    env = {**os.environ, 'GIT_COMMITTER_DATE': (STAMP + timedelta(seconds=seconds)).isoformat(),
           'GIT_AUTHOR_DATE': STAMP.isoformat()}
    args = ['git', 'commit', '-qam', subject]
    if amend:
        args.append('--amend')
    subprocess.run(args, cwd=root, env=env, check=True, capture_output=True)
    return git(root, 'rev-parse', 'HEAD')


def evidence(w, offset=-5, command=None, result='ok', timestamp=None, agent='quiet', text=''):
    """Write a Bash call and its paired result, with independently specified time."""
    path = Path(tx(w['home'], agent, MODELS['sonnet'], ('working',)))
    call = {'type': 'assistant', 'timestamp': timestamp if timestamp is not None else
            (STAMP + timedelta(seconds=offset)).astimezone(timezone(timedelta(hours=-7))).isoformat(),
            'message': {'role': 'assistant', 'model': MODELS['sonnet'], 'content': [
                {'type': 'tool_use', 'id': 'quiet-1', 'name': 'Bash', 'input': {
                    'command': command if command is not None else 'git commit -am "quiet work" -q 2>&1 | head -1'}}]}}
    response = {'type': 'user', 'message': {'role': 'user', 'content': [
        {'type': 'tool_result', 'tool_use_id': 'other' if result == 'wrong_id' else 'quiet-1',
         'is_error': result == 'error', 'content': text}]}}
    with path.open('a') as out:
        out.write(json.dumps(call) + '\n')
        if result != 'missing':
            out.write(json.dumps(response) + '\n')
        if result == 'duplicate':
            out.write(json.dumps(response) + '\n')
    return str(path)


def verdict(w, head, workers, reviewers=(), git_fn=None):
    """Supply independent approval and old plain evidence for the branch's first commit."""
    plain = tx(w['home'], 'plain', MODELS['sonnet'], ('done',), (w['out1'],))
    reviewer = tx(w['home'], 'approve', MODELS['opus'], (approve(head),), (head,))
    return check(w, head, [plain, *workers], [reviewer, *reviewers], git_fn=git_fn)


def refused(w, head, workers, reviewers=(), git_fn=None):
    """Require specifically the missing authorship line for the target SHA."""
    log = verdict(w, head, workers, reviewers, git_fn)
    assert rp.rules_in(log) == {'b'}
    assert f'(b) {head[:12]}' in log


def test_quiet_worker_commit_proven(work):
    """A real quiet worker commit with matched Bash result proves rule (b)."""
    head = quiet(work)
    assert verdict(work, head, [evidence(work)]) == ''


@pytest.mark.parametrize('command,valid', [
    ('cd ROOT && git commit -qm "quiet work"', True),
    ('cd ROOT/. && git commit -qm "quiet work"', True),
    ('cd /tmp/fake-repo && git commit -qm "quiet work"', False),
    ('cd ROOT/docs && git commit -qm "quiet work"', False),
    ('cd ROOT && echo git commit -qm "quiet work"', False),
    ('cd $HOME && git commit -qm "quiet work"', False),
    ('git commit -qm "quiet work" && cd ROOT', False)])
def test_quiet_commit_cd_prefix(work, command, valid):
    """Only a leading `cd <checkout top level> && ` is set aside; a commit in another repository or
    a subdirectory path proves nothing (D-6502)."""
    head = quiet(work)
    worker = evidence(work, command=command.replace('ROOT', str(work['root'])))
    if valid:
        assert verdict(work, head, [worker]) == ''
    else:
        refused(work, head, [worker])


@pytest.mark.parametrize('command,text,valid', [
    ('git commit -am "quiet work" -q 2>&1 | head -1', 'nothing to commit, working tree clean', False),
    ('git commit -am "quiet work" -q 2>&1 | head -1', 'error: pre-commit hook refused', False),
    ('git commit -qm "quiet work" | head -1', 'fatal: unable to auto-detect email address', False),
    ('git commit -am "quiet work" -q 2>&1 | head -1', '(Bash completed with no output)', True),
    ('git commit -am "quiet work" 2>&1 | head -1', '[claude/task/T999-x 1a2b3c4] quiet work', True),
    ('git commit -am "quiet work" 2>&1 | head -1', '[claude/task/T999-x 1a2b3c] quiet work', False),
    ('git commit -qm "quiet work"', 'nothing to commit, working tree clean', True)])
def test_quiet_commit_piped_failure(work, command, text, valid):
    """A `| head -1` call exits 0 even when the commit failed, so its output must be empty or Git's
    success line (D-6502); an unpiped call relies on its error flag."""
    head = quiet(work)
    worker = evidence(work, command=command, text=text)
    if valid:
        assert verdict(work, head, [worker]) == ''
    else:
        refused(work, head, [worker])


@pytest.mark.parametrize('actor', ['reviewer_only', 'overlapping_path', 'alias_overlap', 'session_path'])
def test_quiet_commit_wrong_actor(work, actor):
    """Reviewers, aliased overlap and main session files cannot prove quiet commits."""
    head = quiet(work)
    path = evidence(work)
    if actor == 'session_path':
        session = Path(path).parent.parent / 'session.jsonl'
        session.write_bytes(Path(path).read_bytes())
        refused(work, head, [str(session)])
    elif actor == 'alias_overlap':
        alias = Path(path).parent / 'agent-alias.jsonl'
        alias.symlink_to(path)
        refused(work, head, [str(alias)], [path])
    else:
        refused(work, head, [] if actor == 'reviewer_only' else [path], [path])


@pytest.mark.parametrize('offset,valid', [(-300, True), (-301, False), (1, False), (0, True)])
def test_quiet_commit_window(work, offset, valid):
    """Inclusive five-minute window, with offset-aware non-UTC call timestamps."""
    head = quiet(work)
    worker = evidence(work, offset=offset)
    if valid:
        assert verdict(work, head, [worker]) == ''
    else:
        refused(work, head, [worker])


@pytest.mark.parametrize('result', ['missing', 'wrong_id', 'duplicate', 'error'])
def test_quiet_commit_result_binding(work, result):
    """Missing, wrong, duplicated or failed tool results cannot prove a commit."""
    head = quiet(work)
    refused(work, head, [evidence(work, result=result)])


@pytest.mark.parametrize('reset', [False, True])
def test_quiet_commit_intervening_commit(work, reset):
    """The first commit after the call must be the target, even across reset."""
    first = quiet(work, 'other work', -2)
    if reset:
        git(work['root'], 'reset', '--hard', work['c1'])
    head = quiet(work)
    workers = [evidence(work)]
    if not reset:
        workers.append(tx(work['home'], 'first', MODELS['sonnet'], (),
                          (f"[{BRANCH} {first[:12]}] other work",)))
    refused(work, head, workers)


@pytest.mark.parametrize('command', ['git commit -qm "wrong subject"', 'git commit -qm wrong | echo "quiet work"'])
def test_quiet_commit_subject_mismatch(work, command):
    """A different message or unrelated argument does not bind the subject."""
    refused(work, quiet(work), [evidence(work, command=command)])


def test_quiet_commit_duplicate_subject(work):
    """A prior plain-proven commit with the same subject still makes quiet proof ambiguous."""
    first, out = commit(work['root'], 'docs/k10/b.md', 'one', SUBJECT)
    head = quiet(work)
    assert first != head
    refused(work, head, [tx(work['home'], 'first', MODELS['sonnet'], (), (out,)), evidence(work)])


def test_quiet_commit_expired_reflog(work):
    """An expired reflog cannot establish quiet evidence."""
    head = quiet(work)
    git(work['root'], 'reflog', 'expire', '--expire=all', '--expire-unreachable=all', '--all')
    refused(work, head, [evidence(work)])


def test_quiet_commit_duplicate_reflog_entry(work):
    """A duplicated target commit row is ambiguous even with a matching call."""
    from test_runner_review_proof import gitter
    head = quiet(work)
    real = gitter(work['root'])

    def duplicate(*args):
        """Return real Git output except for a deliberately duplicated commit row."""
        value = real(*args)
        if args[0] == 'reflog' and value:
            row = next(line for line in value.splitlines() if head in line and SUBJECT in line)
            return row + '\n' + value
        return value

    refused(work, head, [evidence(work)], git_fn=duplicate)


@pytest.mark.parametrize('command,valid,asked', [
    ('git commit -qm "quiet work"', True, False),
    ('cd ROOT && git commit -qm "quiet work"', True, True),
    ('cd /tmp/fake-repo && git commit -qm "quiet work"', False, True)])
def test_quiet_commit_toplevel_only_for_cd_prefix(work, command, valid, asked):
    """The checkout's top level is looked up only when a `cd` prefix must be checked, so a plain
    commit makes no extra Git call and a `cd` to another path is still refused (D-6503)."""
    from test_runner_review_proof import gitter
    head = quiet(work)
    real = gitter(work['root'])
    calls = []

    def recording(*args):
        """Record each Git call and return the real output."""
        calls.append(args)
        return real(*args)

    worker = evidence(work, command=command.replace('ROOT', str(work['root'])))
    if valid:
        assert verdict(work, head, [worker], git_fn=recording) == ''
    else:
        refused(work, head, [worker], git_fn=recording)
    assert calls.count(('rev-parse', '--show-toplevel')) == (1 if asked else 0)


@pytest.mark.parametrize('command', ['echo git commit -qm "quiet work"', '# git commit -qm "quiet work"',
    'git log --grep="git commit quiet work"', 'git commit --dry-run -m "quiet work"',
    'git commit-tree HEAD -m "quiet work"'])
def test_quiet_commit_not_a_commit_command(work, command):
    """Text resembling a commit command is not an actual commit invocation."""
    refused(work, quiet(work), [evidence(work, command=command)])


@pytest.mark.parametrize('edit', [False, True])
def test_quiet_merge_not_proven(work, edit, monkeypatch):
    """Clean main merges retain their exemption; edited merges need plain evidence."""
    start = work['main']
    monkeypatch.setenv('GIT_COMMITTER_DATE', STAMP.isoformat())
    head = _merge(work, edit)
    plain = tx(work['home'], 'plain', MODELS['sonnet'], (), (work['out1'],))
    reviewer = tx(work['home'], 'review', MODELS['opus'], (approve(head),), (head,))
    log = check(work, head, [plain, evidence(work, command='git commit -qm "merge main"')],
                [reviewer], start=start)
    assert rp.rules_in(log) == ({'b'} if edit else set())


def test_quiet_amend_proven(work):
    """A uniquely matched real amend is a quiet commit."""
    head = quiet(work, amend=True)
    assert verdict(work, head, [evidence(work, command='git commit --amend -qm "quiet work"')]) == ''


def test_plain_commit_still_proven(work):
    """Printed commit evidence works without timestamps or a reflog."""
    git(work['root'], 'reflog', 'expire', '--expire=all', '--all')
    assert verdict(work, work['c1'], []) == ''


@pytest.mark.parametrize('timestamp,command', [('invalid', None), ('2026-11-30T18:00:00', None), (None, 3)])
def test_quiet_proof_malformed_data(work, timestamp, command):
    """Malformed call fields cannot prove rule (b)."""
    refused(work, quiet(work), [evidence(work, timestamp=timestamp, command=command)])


def test_subsecond_call_and_same_second_order(work):
    """D-6117: floor fractional call timestamps; earliest reflog entry wins ties."""
    head = quiet(work)
    stamp = (STAMP + timedelta(microseconds=900000)).isoformat()
    assert verdict(work, head, [evidence(work, timestamp=stamp)]) == ''


def same_second_pair(w):
    """D-6440: two real same-second commits whose SHA order opposes their reflog order, rebuilt with a new
    subject (and tree) until it holds; each retry's reflog is expired so only the final pair remains."""
    for n in range(64):
        if n:
            git(w['root'], 'reset', '-q', '--hard', w['c1'])
            git(w['root'], 'reflog', 'expire', '--expire=all', '--expire-unreachable=all', '--all')
        first_subject = f'z other work {n}'
        first = quiet(w, first_subject)
        head = quiet(w)
        if first > head:
            return first_subject, first, head
    raise AssertionError('no SHA pair in the needed order')


def test_same_second_intervening_commit(work):
    first_subject, first, head = same_second_pair(work)
    rows = git(work['root'], 'reflog', '--date=iso-strict', '--format=%H%x09%gd%x09%gs').splitlines()
    assert [row.split('\t')[0] for row in rows[:2]] == [head, first]
    assert all(datetime.fromisoformat(row.split('\t')[1].split('@{')[1][:-1]) == STAMP for row in rows[:2])
    assert first_subject > SUBJECT
    assert first > head  # ascending SHA or subject would choose the wrong first entry
    plain = tx(work['home'], 'first', MODELS['sonnet'], (), (f"[{BRANCH} {first[:12]}] {first_subject}",))
    refused(work, head, [plain, evidence(work, offset=0)])
    later = tx(work['home'], 'later', MODELS['sonnet'], (), (f"[{BRANCH} {head[:12]}] {SUBJECT}",))
    assert verdict(work, head, [later, evidence(work, offset=0, agent='early',
                   command=f'git commit -qm "{first_subject}"')]) == ''


def test_quoted_pipe_does_not_hide_dry_run(work):
    """A quoted pipe is an argument, not a shell pipeline."""
    command = 'git commit -qm "quiet work" "|" --dry-run'
    refused(work, quiet(work), [evidence(work, command=command)])

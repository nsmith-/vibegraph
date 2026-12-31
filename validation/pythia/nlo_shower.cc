// Shower an NLO Les Houches file (S and H events, signed weights) through
// Pythia 8 and record, per Les Houches event, its weight, what the FxFx jet
// matching decided about it and the showered event's observables.
//
// The settings come from a Pythia command file. With `JetMatching:doFxFx = on`
// the matching hook is the one MadGraph's own driver attaches
// (srcPythia8/Pythia83.cc, through CombineMatchingInput: JetMatchingMadgraph
// for scheme 1), subclassed here only to observe it: every decision is the base
// class's. Without it no event is vetoed.
//
// Output, one tab-separated line of numbers per Les Houches event in file
// order; -1 where a quantity was not reached:
//   index       position in the file, from 0
//   weight      Info::weight() at the process level: XWGTUP with its sign (pb)
//   npNLO       the event's `npNLO` attribute; -1 without one
//   n_match, n_heavy, n_weak
//               partons per class of the matching: type 0 (matched light), 1
//               (heavier than nQmatch), 2 (light, production scale off SCALUP)
//   proc_veto   doVetoProcessLevel's decision
//   veto_stage  0 passed, 1 vetoed on the matched light partons, 2 on the heavy,
//               3 on the unmatched ("weak") ones
//   veto_code   the base class's return code at that stage: 0 none, 1 fewer jets
//               than partons, 2 more jets, 3 a harder extra jet, 4 a jet without
//               a parton
//   accepted    whether Pythia::next() returned the event
//   dj0 dj1 dj2 JetMatchingMadgraph::getDJR()[0..2] (GeV), over the coloured
//               partons that descend from no heavy or weak parton; also for
//               vetoed events
// and, for accepted events:
//   mll ptll yll     the lepton pair: the hardest final l- and l+
//   ptj1 njet        anti-kT R = 0.4 on the final coloured partons (no beam
//                    remnants), |y| < 4.5: the leading pT, and the count above
//                    20 GeV
//   d01 d12 d23      the kT, R = 1 clustering scales of the same partons (GeV)
//
// A summary block follows on stdout, prefixed `NLO `.
//
// Usage: nlo_shower <settings.cmnd> <out.tsv>
#include "Pythia8/Pythia.h"
#include "Pythia8Plugins/JetMatching.h"

#include <cstdio>
#include <fstream>
#include <vector>

using namespace Pythia8;

namespace {

constexpr double JET_R = 0.4;
constexpr double JET_Y_MAX = 4.5;
constexpr double JET_PT_MIN = 20.0;
constexpr int REMNANT_STATUS = 63;

struct Record {
  double weight = 0.;
  int npNLO = -1;
  int nType[3] = {-1, -1, -1};
  int procVeto = 0;
  int vetoStage = -1;
  int vetoCode = -1;
  int accepted = 0;
  vector<double> djr;
  double mll = -1., ptll = -1., yll = 0.;
  double ptj1 = -1.;
  int nJet = -1;
  vector<double> kt;
};

Record begin(const Info& info) {
  Record r;
  r.weight = info.weight();
  string n = info.getEventAttribute("npNLO", true);
  if (!n.empty()) r.npNLO = atoi(n.c_str());
  return r;
}

// Both hooks see each Les Houches event once at the process level, which is
// what keeps the records in file order.
class Observer : public UserHooks {
 public:
  explicit Observer(vector<Record>& r) : records(r) {}
  bool canVetoProcessLevel() override { return true; }
  bool doVetoProcessLevel(Event&) override {
    records.push_back(begin(*infoPtr));
    return false;
  }

 private:
  vector<Record>& records;
};

class ObservedMatching : public JetMatchingMadgraph {
 public:
  explicit ObservedMatching(vector<Record>& r) : records(r) {}

  bool doVetoProcessLevel(Event& process) override {
    records.push_back(begin(*infoPtr));
    bool veto = JetMatchingMadgraph::doVetoProcessLevel(process);
    records.back().procVeto = veto ? 1 : 0;
    countClasses();
    return veto;
  }

  // Called again when Pythia retries an event whose later stages failed; the
  // last attempt is the one that counts.
  bool doVetoPartonLevelEarly(const Event& event) override {
    Record& r = records.back();
    r.vetoStage = r.vetoCode = 0;
    bool veto = JetMatchingMadgraph::doVetoPartonLevelEarly(event);
    countClasses();
    r.djr = getDJR();
    return veto;
  }

  int matchPartonsToJetsLight() override {
    return note(1, JetMatchingMadgraph::matchPartonsToJetsLight());
  }
  int matchPartonsToJetsHeavy() override {
    return note(2, JetMatchingMadgraph::matchPartonsToJetsHeavy());
  }
  // The weak-parton stage is not virtual, so its code is read by asking again: it
  // works on a copy of the event it is given.
  bool matchPartonsToJets(int iType) override {
    bool veto = JetMatchingMadgraph::matchPartonsToJets(iType);
    if (veto && iType == 2) note(3, matchPartonsToJetsOther());
    return veto;
  }

 private:
  void countClasses() {
    for (int i = 0; i < 3; ++i) records.back().nType[i] = typeIdx[i].size();
  }
  int note(int stage, int code) {
    if (code > 0) {
      records.back().vetoStage = stage;
      records.back().vetoCode = code;
    }
    return code;
  }
  vector<Record>& records;
};

class ColouredPartons : public SlowJetHook {
 public:
  bool include(int i, const Event& event, Vec4&, double&) override {
    return event[i].colType() != 0 && event[i].statusAbs() != REMNANT_STATUS;
  }
};

void analyse(const Event& event, SlowJet& antiKt, SlowJet& kt, Record& r) {
  int iMinus = 0, iPlus = 0;
  for (int i = 0; i < event.size(); ++i) {
    if (!event[i].isFinal() || !event[i].isLepton() || !event[i].isCharged()) continue;
    int& best = event[i].id() > 0 ? iMinus : iPlus;
    if (best == 0 || event[i].pT() > event[best].pT()) best = i;
  }
  if (iMinus > 0 && iPlus > 0) {
    Vec4 pair = event[iMinus].p() + event[iPlus].p();
    r.mll = pair.mCalc();
    r.ptll = pair.pT();
    r.yll = pair.rap();
  }

  antiKt.analyze(event);
  r.nJet = 0;
  for (int i = 0; i < antiKt.sizeJet(); ++i) {
    if (abs(antiKt.y(i)) > JET_Y_MAX) continue;
    r.ptj1 = max(r.ptj1, antiKt.pT(i));
    if (antiKt.pT(i) > JET_PT_MIN) ++r.nJet;
  }

  vector<double> steps;
  if (kt.setup(event)) {
    while (kt.sizeAll() - kt.sizeJet() > 0) {
      steps.push_back(sqrt(kt.dNext()));
      kt.doStep();
    }
  }
  r.kt.assign(steps.rbegin(), steps.rend());
}

}  // namespace

int main(int argc, char** argv) {
  if (argc != 3) {
    cerr << "usage: " << argv[0] << " <settings.cmnd> <out.tsv>" << endl;
    return 2;
  }
  Pythia pythia;
  if (!pythia.readFile(argv[1])) {
    cerr << "NLO error: cannot read " << argv[1] << endl;
    return 2;
  }
  vector<Record> records;
  bool fxfx = pythia.flag("JetMatching:doFxFx");
  if (fxfx) {
    pythia.setUserHooksPtr(make_shared<ObservedMatching>(records));
  } else {
    pythia.setUserHooksPtr(make_shared<Observer>(records));
  }
  if (!pythia.init()) {
    cout << "NLO init failed" << endl;
    return 1;
  }

  cout << "NLO version " << pythia.parm("Pythia:versionNumber") << endl;
  cout << "NLO settings doFxFx " << fxfx << " merge "
       << pythia.flag("JetMatching:merge") << " qCut "
       << pythia.parm("JetMatching:qCut") << " qCutME "
       << pythia.parm("JetMatching:qCutME") << " nJetMax "
       << pythia.mode("JetMatching:nJetMax") << " nQmatch "
       << pythia.mode("JetMatching:nQmatch") << " productionScalesFromLHEF "
       << pythia.flag("Beams:setProductionScalesFromLHEF") << " pdf "
       << pythia.word("PDF:pSet") << " seed " << pythia.mode("Random:seed")
       << endl;
  cout << "NLO strategy " << pythia.info.lhaStrategy() << endl;
  cout << "NLO jets antikt_R " << JET_R << " y_max " << JET_Y_MAX << " pt_min "
       << JET_PT_MIN << endl;

  ColouredPartons partons;
  SlowJet antiKt(-1, JET_R, 0., 1e3, 2, 2, &partons);
  // Stepwise clustering needs SlowJet's native engine, not its fjcore one.
  SlowJet kt(1, 1.0, 0., 1e3, 2, 2, &partons, false);

  int nFailed = 0;
  while (true) {
    if (!pythia.next()) {
      if (pythia.info.atEndOfFile()) break;
      ++nFailed;
      continue;
    }
    records.back().accepted = 1;
    analyse(pythia.event, antiKt, kt, records.back());
  }

  std::ofstream out(argv[2]);
  out.precision(10);
  for (size_t i = 0; i < records.size(); ++i) {
    const Record& r = records[i];
    out << i << '\t' << r.weight << '\t' << r.npNLO;
    for (int n : r.nType) out << '\t' << n;
    out << '\t' << r.procVeto << '\t' << r.vetoStage << '\t' << r.vetoCode << '\t'
        << r.accepted;
    for (size_t k = 0; k < 3; ++k) out << '\t' << (k < r.djr.size() ? r.djr[k] : -1.);
    out << '\t' << r.mll << '\t' << r.ptll << '\t' << r.yll << '\t' << r.ptj1 << '\t'
        << r.nJet;
    for (size_t k = 0; k < 3; ++k) out << '\t' << (k < r.kt.size() ? r.kt[k] : -1.);
    out << '\n';
  }
  out.close();

  cout << "NLO records " << records.size() << " failed_next " << nFailed << endl;
  pythia.stat();
  return 0;
}

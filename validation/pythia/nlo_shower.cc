// Shower an aMC@NLO Les Houches file (S and H events, signed weights) through
// Pythia 8, with FxFx jet matching when the settings ask for it.
//
// The settings come from a Pythia command file with the content aMC@NLO's own
// script writes (MCatNLO_MadFKS_PYTHIA8.Script); the matching hook is the one
// its driver Pythia83.cc installs, CombineMatchingInput, which hands
// `JetMatching:scheme = 1` to JetMatchingMadgraph.
//
// Prints, prefixed `NLO `: the version, the settings that decide the matching,
// and per `npNLO` attribute (-1 where the file has none) the events read, the
// events accepted, and the accepted cross section as sum(w)/N in pb with its
// statistical error, followed by the mean pT of the lepton pair.
//
// Build, with the Pythia and LHAPDF of one pixi environment at $P:
//   c++ -O2 -std=c++17 -I$P/include nlo_shower.cc -o nlo_shower (one line)
//     -L$P/lib -Wl,-rpath,$P/lib -lpythia8 -lz -ldl
// Usage: nlo_shower <settings.cmnd> <events.lhe[.gz]> [max_events]
#include "Pythia8/Pythia.h"
#include "Pythia8Plugins/CombineMatchingInput.h"

#include <chrono>
#include <cstdlib>
#include <map>

using namespace Pythia8;

namespace {

struct Tally {
  long read = 0, accepted = 0;
  double w = 0., w2 = 0., wpt = 0.;
};

// Counts every event that reaches the shower, vetoed or not, by multiplicity.
class CountingMatching : public JetMatchingMadgraph {
 public:
  std::map<int, Tally>& tallies;
  explicit CountingMatching(std::map<int, Tally>& t) : tallies(t) {}
  bool doVetoProcessLevel(Event& process) override {
    string np = infoPtr->getEventAttribute("npNLO", true);
    ++tallies[np.empty() ? -1 : std::atoi(np.c_str())].read;
    return JetMatchingMadgraph::doVetoProcessLevel(process);
  }
};

}  // namespace

int main(int argc, char** argv) {
  if (argc < 3) {
    cerr << "usage: " << argv[0] << " <settings.cmnd> <events.lhe[.gz]> [max]" << endl;
    return 2;
  }
  Pythia pythia;
  if (!pythia.readFile(argv[1])) return 2;
  pythia.readString("Beams:frameType = 4");
  pythia.readString(string("Beams:LHEF = ") + argv[2]);
  long maxEvents = argc > 3 ? std::atol(argv[3]) : -1;

  std::map<int, Tally> tallies;
  bool fxfx = pythia.flag("JetMatching:doFxFx");
  if (fxfx) pythia.setUserHooksPtr(make_shared<CountingMatching>(tallies));
  if (!pythia.init()) {
    cout << "NLO init failed" << endl;
    return 1;
  }
  cout << "NLO version " << pythia.parm("Pythia:versionNumber") << " doFxFx " << fxfx
       << " qCut " << pythia.parm("JetMatching:qCut") << " qCutME "
       << pythia.parm("JetMatching:qCutME") << " nJetMax "
       << pythia.mode("JetMatching:nJetMax") << endl;

  auto start = std::chrono::steady_clock::now();
  long failed = 0;
  while (maxEvents < 0 || pythia.info.nTried() < maxEvents) {
    if (!pythia.next()) {
      if (pythia.info.atEndOfFile()) break;
      ++failed;
      continue;
    }
    string np = pythia.info.getEventAttribute("npNLO", true);
    Tally& t = tallies[np.empty() ? -1 : std::atoi(np.c_str())];
    if (!fxfx) ++t.read;
    Vec4 pair;
    for (int id : {11, -11})
      for (int i = pythia.event.size() - 1; i > 0; --i)
        if (pythia.event[i].isFinal() && pythia.event[i].id() == id) {
          pair += pythia.event[i].p();
          break;
        }
    // For a weighted Les Houches strategy (-4) this is the file's weight, in pb.
    double w = pythia.info.weight();
    ++t.accepted;
    t.w += w;
    t.w2 += w * w;
    t.wpt += w * pair.pT();
  }
  double seconds =
      std::chrono::duration<double>(std::chrono::steady_clock::now() - start).count();
  long n = pythia.info.nTried();
  Tally all;
  for (const auto& kv : tallies) {
    all.read += kv.second.read;
    all.accepted += kv.second.accepted;
    all.w += kv.second.w;
    all.w2 += kv.second.w2;
    all.wpt += kv.second.wpt;
  }
  auto print = [&](const string& name, const Tally& t) {
    cout << "NLO np " << name << " read " << t.read << " accepted " << t.accepted
         << " sigma_pb " << t.w / n << " +- " << sqrt(max(0., t.w2 - t.w * t.w / n)) / n
         << " mean_pT_ee " << (t.w != 0. ? t.wpt / t.w : 0.) << endl;
  };
  for (const auto& kv : tallies) print(std::to_string(kv.first), kv.second);
  print("all", all);
  cout << "NLO tried " << n << " failed_or_vetoed " << failed << " seconds " << seconds
       << " ms_per_event " << 1e3 * seconds / n << endl;
  pythia.stat();
  return 0;
}

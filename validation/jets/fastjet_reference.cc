// Clusters the events read from standard input with FastJet and prints what the
// jet module is compared with. gen_fastjet_reference.py writes the input and reads
// the output; see there for the table.
//
// Input, per event:   power radius n, then n lines "E px py pz".
// Output, per event:  "jets N", N lines "E px py pz y eta : constituents",
//                     "dmerge" and "dmergemax", n values each, for 0 .. n-1 jets.
#include <algorithm>
#include <cstdio>
#include <iostream>
#include <vector>

#include "fastjet/ClusterSequence.hh"

int main() {
  fastjet::ClusterSequence::set_fastjet_banner_stream(nullptr);
  int power, n;
  double radius;
  while (std::cin >> power >> radius >> n) {
    std::vector<fastjet::PseudoJet> particles;
    for (int i = 0; i < n; ++i) {
      double e, px, py, pz;
      if (!(std::cin >> e >> px >> py >> pz)) return 1;
      particles.emplace_back(px, py, pz, e);
      particles.back().set_user_index(i);
    }
    const fastjet::JetAlgorithm algorithm = power == 1   ? fastjet::kt_algorithm
                                            : power == 0 ? fastjet::cambridge_algorithm
                                                         : fastjet::antikt_algorithm;
    // The recombination scheme defaults to E_scheme.
    const fastjet::ClusterSequence sequence(particles, fastjet::JetDefinition(algorithm, radius));
    const auto jets = fastjet::sorted_by_pt(sequence.inclusive_jets(0.0));
    std::printf("jets %zu\n", jets.size());
    for (const auto &jet : jets) {
      std::printf("%.17g %.17g %.17g %.17g %.17g %.17g :", jet.E(), jet.px(), jet.py(), jet.pz(),
                  jet.rap(), jet.eta());
      std::vector<int> members;
      for (const auto &p : jet.constituents()) members.push_back(p.user_index());
      std::sort(members.begin(), members.end());
      for (int i : members) std::printf(" %d", i);
      std::printf("\n");
    }
    std::printf("dmerge");
    for (int k = 0; k < n; ++k) std::printf(" %.17g", sequence.exclusive_dmerge(k));
    std::printf("\ndmergemax");
    for (int k = 0; k < n; ++k) std::printf(" %.17g", sequence.exclusive_dmerge_max(k));
    std::printf("\n");
  }
  return 0;
}

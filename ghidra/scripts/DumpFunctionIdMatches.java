// Match every function against Ghidra's bundled Function ID databases
// (Visual C++ runtime libraries) and write the matches as a TSV:
// address, current name, matched names (|-separated), library, overall score.
// Only a function whose matches all share one name is a usable candidate;
// the caller decides what to apply.
//
// Arguments: OUT.tsv [score threshold, default Ghidra's]
//@category OpenRebellion

import ghidra.app.script.GhidraScript;
import ghidra.feature.fid.db.FidFile;
import ghidra.feature.fid.db.FidFileManager;
import ghidra.feature.fid.db.FidQueryService;
import ghidra.feature.fid.service.FidMatch;
import ghidra.feature.fid.service.FidSearchResult;
import ghidra.feature.fid.service.FidService;

import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.TreeSet;

public class DumpFunctionIdMatches extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        FidService service = new FidService();
        float threshold = args.length > 1 ? Float.parseFloat(args[1]) : service.getDefaultScoreThreshold();
        for (FidFile file : FidFileManager.getInstance().getFidFiles()) {
            boolean x86 = file.getName().contains("x86");
            file.setActive(x86);
            println("fidb " + file.getName() + " active=" + x86);
        }
        int written = 0;
        try (FidQueryService query = service.openFidQueryService(currentProgram.getLanguage(), false);
             PrintWriter out = new PrintWriter(args[0], StandardCharsets.UTF_8)) {
            List<FidSearchResult> results = service.processProgram(currentProgram, query, threshold, monitor);
            for (FidSearchResult result : results) {
                if (result.matches == null || result.matches.isEmpty()) {
                    continue;
                }
                TreeSet<String> names = new TreeSet<>();
                TreeSet<String> libraries = new TreeSet<>();
                float best = 0;
                for (FidMatch match : result.matches) {
                    names.add(match.getFunctionRecord().getName());
                    libraries.add(match.getLibraryRecord().getLibraryFamilyName() + " "
                        + match.getLibraryRecord().getLibraryVersion() + " "
                        + match.getLibraryRecord().getLibraryVariant());
                    best = Math.max(best, match.getOverallScore());
                }
                out.println(result.function.getEntryPoint() + "\t" + result.function.getName() + "\t"
                    + String.join("|", names) + "\t" + String.join("|", libraries) + "\t" + best);
                written++;
            }
        }
        println("matched functions: " + written);
    }
}

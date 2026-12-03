// Create a structure for every class-record layout in record-fields.tsv (the
// *SD.DAT record at +0x28 of the record object) and point each class's
// `ClassRecord` field (+0x2c) at its record type (class-records.tsv), so a
// method's `this->ClassRecord->hull` reads by name. Run after
// ApplyClassTypes.java, which rebuilds the class structures without it.
// Optionally decompiles every method of those classes into OUTPUT_DIR.
//
// Arguments: record-fields.tsv class-records.tsv [OUTPUT_DIR]
//@category OpenRebellion

import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.data.CategoryPath;
import ghidra.program.model.data.DataType;
import ghidra.program.model.data.DataTypeConflictHandler;
import ghidra.program.model.data.DataTypeManager;
import ghidra.program.model.data.PointerDataType;
import ghidra.program.model.data.ShortDataType;
import ghidra.program.model.data.IntegerDataType;
import ghidra.program.model.data.Structure;
import ghidra.program.model.data.StructureDataType;
import ghidra.program.model.data.VoidDataType;
import ghidra.program.model.listing.Function;
import ghidra.program.model.symbol.Namespace;
import ghidra.program.model.symbol.Symbol;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

public class ApplyRecordTypes extends GhidraScript {
    private static final int CLASS_RECORD = 0x2c;

    private record Field(int offset, int size, String name, String dat) {}

    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        Map<String, List<Field>> layouts = new LinkedHashMap<>();
        for (String line : Files.readAllLines(new File(args[0]).toPath(), StandardCharsets.UTF_8)) {
            String[] c = line.split("\t", -1);
            if (c.length < 5 || !c[1].startsWith("0x")) {
                continue;
            }
            layouts.computeIfAbsent(c[0], key -> new ArrayList<>())
                .add(new Field(Integer.decode(c[1]), Integer.parseInt(c[2]), c[3], c[4]));
        }

        DataTypeManager types = currentProgram.getDataTypeManager();
        Map<String, DataType> records = new LinkedHashMap<>();
        for (Map.Entry<String, List<Field>> entry : layouts.entrySet()) {
            int size = 0;
            for (Field field : entry.getValue()) {
                size = Math.max(size, field.offset() + field.size());
            }
            StructureDataType structure = new StructureDataType(CategoryPath.ROOT, entry.getKey(), (size + 3) & ~3, types);
            structure.replaceAtOffset(0, new PointerDataType(VoidDataType.dataType), 4, "vtable", null);
            for (Field field : entry.getValue()) {
                DataType kind = field.size() == 2 ? ShortDataType.dataType : IntegerDataType.dataType;
                structure.replaceAtOffset(field.offset(), kind, field.size(), field.name(),
                    "DAT +0x" + Integer.toHexString(field.offset() - 0x28) + " (" + field.dat() + ")");
            }
            records.put(entry.getKey(), types.addDataType(structure, DataTypeConflictHandler.REPLACE_HANDLER));
        }

        int pointed = 0;
        List<String> classes = new ArrayList<>();
        for (String line : Files.readAllLines(new File(args[1]).toPath(), StandardCharsets.UTF_8)) {
            String[] c = line.split("\t", -1);
            if (c.length < 2 || c[0].equals("class")) {
                continue;
            }
            DataType found = types.getDataType(new CategoryPath("/"), c[0]);
            DataType record = records.get(c[1]);
            if (!(found instanceof Structure structure) || record == null
                || structure.getLength() < CLASS_RECORD + 4) {
                println("skipped " + c[0]);
                continue;
            }
            structure.replaceAtOffset(CLASS_RECORD, new PointerDataType(record, types), 4, "ClassRecord",
                c[1] + " (derive_record_types.py)");
            classes.add(c[0]);
            pointed++;
        }
        println("records: " + records.size() + ", classes pointed: " + pointed);

        if (args.length < 3) {
            return;
        }
        File out = new File(args[2]);
        out.mkdirs();
        DecompInterface decompiler = new DecompInterface();
        decompiler.openProgram(currentProgram);
        int written = 0;
        for (String name : classes) {
            for (Symbol symbol : currentProgram.getSymbolTable().getSymbols(name)) {
                if (!(symbol.getObject() instanceof Namespace namespace)) {
                    continue;
                }
                for (Symbol member : currentProgram.getSymbolTable().getSymbols(namespace)) {
                    Function function = getFunctionAt(member.getAddress());
                    if (function == null || !function.getEntryPoint().equals(member.getAddress())) {
                        continue;
                    }
                    DecompileResults result = decompiler.decompileFunction(function, 60, monitor);
                    if (result.decompileCompleted()) {
                        Files.writeString(new File(out, "FUN_" + function.getEntryPoint() + ".c").toPath(),
                            result.getDecompiledFunction().getC(), StandardCharsets.UTF_8);
                        written++;
                    }
                }
            }
        }
        decompiler.dispose();
        println("decompiled: " + written);
    }
}

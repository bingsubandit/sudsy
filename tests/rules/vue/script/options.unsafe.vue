<script>
export default {
  props: {
    a: String,
    b: { type: String, default: '' },
    c: { required: true, type: Number },
    d: Boolean,
    e: [String, Number],
    f: {},
    i: { type: Number, required: false },
    g: Object,
  },
  data() {
    return { h: 2 }
  },
  computed: {
    get k() { return 1 },
    set k(v) {},
  },
  methods: { go() {} },
}
</script>

<script setup>
defineProps(['x', 'y'])
const ok = 1
const model = defineModel()
</script>
